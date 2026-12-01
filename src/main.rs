//! `sim-park-port`: top-level launcher for SimPark (`park-game`).

fn main() -> anyhow::Result<()> {
    park_game::cli::run()
}
