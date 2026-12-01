//! `park-game`: SimPark, played from the player's own game files.

fn main() -> anyhow::Result<()> {
    park_game::cli::run()
}
