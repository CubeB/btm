//! The transport of a multiplayer match (docs/multiplayer-plan.md, sections 4 and 6).
//!
//! Nothing here opens a socket or reads a clock: a session is given the datagrams that arrived and the time, and says which datagrams
//! to send. The program that owns the socket is `btm-netplay` (milestone 3). Nothing here knows the core either: a command is the
//! bytes the core's lockstep hook made of it.
//!
//!  * `discover`: the query a guest sends to find the games on its network, and a host's answer;
//!  * `join`: a guest's `Hello` and the host's `Welcome`;
//!  * `mac`: the keys made from the invite's secret, and the tag that ends every datagram;
//!  * `portmap`: the messages that ask the host's own router to forward its port (NAT-PMP, UPnP);
//!  * `packet`: the datagram's frame, and the window that refuses a replayed one;
//!  * `msg`: the bodies of the packet types of a match;
//!  * `reliable`: items resent until they are acknowledged, taken once and in order;
//!  * `sequencer`: the host's ordering of every player's commands into one bundle a tick;
//!  * `session`: a host and a guest built of those.
pub mod discover;
pub mod invite;
pub mod join;
pub mod mac;
pub mod msg;
pub mod packet;
pub mod portmap;
pub mod reliable;
pub mod sequencer;
pub mod session;
pub mod stun;
mod wire;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_join;
