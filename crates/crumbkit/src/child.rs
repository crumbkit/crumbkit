//! Hands the terminal to another program, such as an editor or a pager,
//! as a crumbkit command's whole response.

pub mod codes;
mod error;
mod hand_over;
mod signals;
#[cfg(test)]
mod testing;

pub use self::hand_over::hand_over;
