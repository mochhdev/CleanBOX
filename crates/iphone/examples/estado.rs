//! Dice en qué paso de la conexión está el iPhone. Solo lee.
#[tokio::main]
async fn main() {
    println!("{:?}", iphone::telefono::estado().await);
}
