//! The board of one solve: items that its portfolio workers publish for each
//! other (D12, brief question 16).
//!
//! The board is append-only and belongs to one solve, so an item never
//! reaches a solve under other assumptions. A reader keeps a cursor into it,
//! reads only the items after the cursor that others published, and learns
//! that nothing is new from one atomic load. Like the incumbent, the board
//! trusts its items and is free of PBQP types (D17); what an item means and
//! when it holds is the publisher's and the reader's business.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

// Parallel workers share one board (D12).
const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Board<(usize, i64)>>();
};

/// The items that the workers of one solve published, oldest first.
#[derive(Debug)]
pub(crate) struct Board<T> {
    items: Mutex<Vec<Published<T>>>,
    /// How many items `items` holds, read without the lock.
    len: AtomicUsize,
}

#[derive(Debug, Clone, Copy)]
struct Published<T> {
    publisher: usize,
    item: T,
}

impl<T: Copy> Board<T> {
    pub(crate) fn new() -> Self {
        Self {
            items: Mutex::new(Vec::new()),
            len: AtomicUsize::new(0),
        }
    }

    /// Appends `item` of worker `publisher`.
    pub(crate) fn publish(&self, publisher: usize, item: T) {
        let mut items = self.items.lock().expect("no worker panics while it holds the board");
        items.push(Published { publisher, item });
        self.len.store(items.len(), Ordering::Release);
    }

    /// Appends to `out` the items after the first `cursor` that workers other
    /// than `reader` published, and moves `cursor` past every item. It takes
    /// the lock only when there are items after the cursor.
    pub(crate) fn read_news(&self, cursor: &mut usize, reader: usize, out: &mut Vec<T>) {
        if self.len.load(Ordering::Acquire) <= *cursor {
            return;
        }
        let items = self.items.lock().expect("no worker panics while it holds the board");
        let news = items[*cursor..]
            .iter()
            .filter(|published| published.publisher != reader)
            .map(|published| published.item);
        out.extend(news);
        *cursor = items.len();
    }
}
