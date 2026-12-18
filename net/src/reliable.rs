//! Reliable, ordered delivery over datagrams (docs/multiplayer-implementation.md, section 4.4): the sender numbers its items and sends every one
//! the other end has not acknowledged, oldest first, in each packet; the receiver takes an item once, in order, by its number, and
//! acknowledges the number of the next it expects. Loss, duplication and reordering of datagrams need nothing more.
use std::collections::VecDeque;

/// The items sent and not yet acknowledged.
#[derive(Clone, Debug)]
pub struct Outbox<T> {
    /// the number of the first item held
    first: u32,
    items: VecDeque<T>,
    cap: usize,
}

impl<T> Outbox<T> {
    /// `first` is the number of the first item that will be pushed; at most `cap` items wait unacknowledged.
    pub fn new(first: u32, cap: usize) -> Outbox<T> {
        Outbox { first, items: VecDeque::new(), cap }
    }
    /// Queues an item and gives its number, or gives the item back when `cap` items already wait.
    pub fn push(&mut self, item: T) -> Result<u32, T> {
        if self.items.len() >= self.cap {
            return Err(item);
        }
        self.items.push_back(item);
        Ok(self.first + self.items.len() as u32 - 1)
    }
    /// The other end expects item `next`: everything before it is dropped. An acknowledgement of what was never sent is ignored.
    pub fn ack(&mut self, next: u32) {
        let n = next.wrapping_sub(self.first) as usize;
        if n <= self.items.len() {
            self.items.drain(..n);
            self.first = next;
        }
    }
    pub fn first(&self) -> u32 {
        self.first
    }
    /// The number the next pushed item gets.
    pub fn next(&self) -> u32 {
        self.first + self.items.len() as u32
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter()
    }
}

/// What has been received in order.
#[derive(Clone, Debug)]
pub struct Inbox {
    next: u32,
}

impl Inbox {
    pub fn new(next: u32) -> Inbox {
        Inbox { next }
    }
    /// The number of the next item expected: what is acknowledged.
    pub fn next(&self) -> u32 {
        self.next
    }
    /// Given the items of a packet, the first numbered `first`: those not yet taken, when the packet joins what was taken. A packet
    /// that starts past the next item expected leaves a gap and gives nothing (the sender always starts at what is unacknowledged, so
    /// such a packet is an old one that crossed a newer acknowledgement, or a forgery).
    pub fn accept<T>(&mut self, first: u32, items: Vec<T>) -> Vec<T> {
        let skip = self.next.wrapping_sub(first) as usize;
        if skip > items.len() {
            return Vec::new();
        }
        let fresh: Vec<T> = items.into_iter().skip(skip).collect();
        self.next = self.next.wrapping_add(fresh.len() as u32);
        fresh
    }
}
