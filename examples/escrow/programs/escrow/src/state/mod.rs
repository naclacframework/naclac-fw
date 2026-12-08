pub mod escrow_state;
pub use escrow_state::*;

#[defined_type] 
pub struct Pair<T> {
     a: T,
     b: T 
}