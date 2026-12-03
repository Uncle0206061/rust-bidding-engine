//! 号牌生成：5 位随机大写字母 + 3 位序号。
use super::types::BidNumber;
use rand::Rng;

pub fn gen_paddle(seq: u32) -> BidNumber {
    let mut rng = rand::thread_rng();
    let letters: String = (0..5).map(|_| (b'A' + rng.gen_range(0..26u8)) as char).collect();
    BidNumber(format!("{}{:03}", letters, seq % 1000))
}