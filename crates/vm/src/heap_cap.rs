//! A per-thread heap budget (merely fork, feature `heap-cap`).
//!
//! RustPython allocates through Rust's global allocator, so the count lives
//! there: a host installs [`CountingAlloc`] around its own allocator,
//!
//! ```ignore
//! #[global_allocator]
//! static ALLOC: rustpython_vm::heap_cap::CountingAlloc<std::alloc::System> =
//!     rustpython_vm::heap_cap::CountingAlloc(std::alloc::System);
//! ```
//!
//! and [`VirtualMachine::set_heap_limit`] arms a byte budget on the calling
//! thread. Every allocation and reallocation on that thread while armed is
//! counted, net of frees, Rust-side allocations the script causes included.
//!
//! Going over never fails the allocation (a null return aborts the process);
//! it marks the budget tripped, and the eval breaker raises before the next
//! instruction. The bound is therefore the limit plus whatever one
//! instruction allocates: a single `'x' * 10**10` still asks for its 10 GB.
//!
//! [`VirtualMachine::set_heap_limit`]: crate::VirtualMachine::set_heap_limit

use core::alloc::{GlobalAlloc, Layout};
use core::cell::Cell;
use core::sync::atomic::{AtomicBool, Ordering};

static INSTALLED: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// Bytes allocated net since arming, and the limit; `limit == 0` is unarmed.
    static USED: Cell<isize> = const { Cell::new(0) };
    static LIMIT: Cell<isize> = const { Cell::new(0) };
    static TRIPPED: Cell<bool> = const { Cell::new(false) };
}

#[inline(always)]
fn mark_installed() {
    if !INSTALLED.load(Ordering::Relaxed) {
        INSTALLED.store(true, Ordering::Relaxed);
    }
}

/// The host's allocator, counted.
pub struct CountingAlloc<A>(pub A);

#[inline(always)]
fn count(delta: isize) {
    // `try_with`: allocations during thread teardown find no thread-locals.
    let _ = LIMIT.try_with(|limit| {
        let limit = limit.get();
        if limit == 0 {
            return;
        }
        let _ = USED.try_with(|used| {
            let now = used.get().saturating_add(delta);
            used.set(now);
            if now > limit {
                let _ = TRIPPED.try_with(|t| t.set(true));
            }
        });
    });
}

unsafe impl<A: GlobalAlloc> GlobalAlloc for CountingAlloc<A> {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        mark_installed();
        count(layout.size() as isize);
        unsafe { self.0.alloc(layout) }
    }

    #[inline]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        mark_installed();
        count(layout.size() as isize);
        unsafe { self.0.alloc_zeroed(layout) }
    }

    #[inline]
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count(-(layout.size() as isize));
        unsafe { self.0.dealloc(ptr, layout) }
    }

    #[inline]
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count(new_size as isize - layout.size() as isize);
        unsafe { self.0.realloc(ptr, layout, new_size) }
    }
}

/// Whether a [`CountingAlloc`] is the global allocator in this process:
/// true once it has served an allocation, which every VM start does.
pub fn installed() -> bool {
    INSTALLED.load(Ordering::Relaxed)
}

/// Arm `limit` bytes on this thread from zero, or disarm with `None`.
pub(crate) fn arm(limit: Option<usize>) {
    let limit = limit.map_or(0, |l| l.clamp(1, isize::MAX as usize) as isize);
    USED.with(|u| u.set(0));
    TRIPPED.with(|t| t.set(false));
    LIMIT.with(|l| l.set(limit));
}

#[inline(always)]
pub(crate) fn tripped() -> bool {
    TRIPPED.try_with(Cell::get).unwrap_or(false)
}

/// Net bytes counted since arming.
pub fn used() -> isize {
    USED.with(Cell::get)
}
