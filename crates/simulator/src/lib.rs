// Связь из A06.2 без кода: иначе Cargo предупреждает о лишней зависимости.
use ledger as _;

pub mod clock;
pub mod fates;
pub mod input;
pub mod model;
pub mod random;
pub mod sender;
