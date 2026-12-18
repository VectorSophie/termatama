//! Save-file compatibility.
//!
//! `tests/fixtures/` holds real `termatama.state` files written by earlier
//! builds (the same `save_snapshot()` + encoder path `src/main.rs` uses), all
//! from the hand-written OSC3 loop program in `save_load.rs` after 1,000 ticks:
//!
//! - `save-v464-50aa43a.state`: master 50aa43a (bincode 1.3.3), whose snapshot
//!   only carried the first 464 bytes of tamalib's memory buffer.
//! - `save-v550-5208ece.state`: 5208ece (bincode 1.3.3), full 550-byte buffer.
//!
//! These files must keep loading, and the current encoder must keep writing
//! the same bytes, whatever library (if any) implements the format.
//!
//! tamalib keeps its state in C globals, so engine checks run in one test.

use termatama::TamaEngine;
use termatama::state::{MEM_BUFFER_SIZE, Snapshot};

const V464: &[u8] = include_bytes!("fixtures/save-v464-50aa43a.state");
const V550: &[u8] = include_bytes!("fixtures/save-v550-5208ece.state");

fn osc3_loop_rom() -> Vec<u16> {
    let mut rom = vec![0u16; 4096];
    let program: [u16; 8] = [0xE0F, 0xE80, 0xB70, 0xE08, 0xEC8, 0xE00, 0xC01, 0x006];
    rom[0x100..0x100 + program.len()].copy_from_slice(&program);
    rom
}

fn assert_fixture_registers(s: &Snapshot) {
    assert_eq!((s.pc, s.x, s.y, s.a, s.b, s.np, s.sp), (0x106, 0xF70, 0, 1, 0, 1, 0));
    assert_eq!((s.flags, s.tick_counter, s.call_depth, s.cpu_halted), (0, 215, 0, 0));
    assert_eq!(s.interrupts.len(), 6);
}

#[test]
fn historical_saves_decode() {
    let old = Snapshot::from_bytes(V464).expect("464-byte-era save decodes");
    assert_fixture_registers(&old);
    assert_eq!(old.memory.len(), 464);

    let cur = Snapshot::from_bytes(V550).expect("550-byte save decodes");
    assert_fixture_registers(&cur);
    assert_eq!(cur.memory.len(), MEM_BUFFER_SIZE);

    // The shared prefix of memory is the same machine state.
    assert_eq!(old.memory[..], cur.memory[..464]);
}

#[test]
fn encoder_is_byte_identical_to_historical_format() {
    for fixture in [V464, V550] {
        let snap = Snapshot::from_bytes(fixture).expect("decode");
        assert_eq!(snap.to_bytes(), fixture, "re-encoding must reproduce the file exactly");
    }
}

#[test]
fn synthetic_snapshot_roundtrips_every_field() {
    let mut snap = Snapshot::from_bytes(V550).expect("decode");
    snap.pc = 0x1ABC;
    snap.x = 0xABC;
    snap.y = 0x123;
    snap.a = 0xF;
    snap.b = 0x7;
    snap.np = 0x1F;
    snap.sp = 0xFE;
    snap.flags = 0xA;
    snap.tick_counter = 0xDEAD_BEEF;
    snap.clk_timer_2hz_timestamp = 1;
    snap.clk_timer_4hz_timestamp = 2;
    snap.clk_timer_8hz_timestamp = 3;
    snap.clk_timer_16hz_timestamp = 4;
    snap.clk_timer_32hz_timestamp = 5;
    snap.clk_timer_64hz_timestamp = 6;
    snap.clk_timer_128hz_timestamp = 7;
    snap.clk_timer_256hz_timestamp = 8;
    snap.prog_timer_timestamp = 0x0102_0304;
    snap.prog_timer_enabled = 1;
    snap.prog_timer_data = 0x55;
    snap.prog_timer_rld = 0xAA;
    snap.call_depth = 9;
    snap.cpu_halted = 1;
    for (i, int) in snap.interrupts.iter_mut().enumerate() {
        int.factor_flag_reg = i as u8;
        int.mask_reg = 0xF - i as u8;
        int.triggered = (i % 2) as u8;
        int.vector = 0x10 * i as u8;
    }
    for (i, b) in snap.memory.iter_mut().enumerate() {
        *b = (i * 7) as u8;
    }

    let bytes = snap.to_bytes();
    assert_eq!(bytes.len(), V550.len());
    let back = Snapshot::from_bytes(&bytes).expect("decode");
    assert_eq!(format!("{back:?}"), format!("{snap:?}"));
    assert_eq!(back.to_bytes(), bytes);
}

#[test]
fn corrupt_saves_are_rejected_not_loaded() {
    assert!(Snapshot::from_bytes(&[]).is_err());
    for cut in [1, 10, 60, V550.len() - 1] {
        assert!(Snapshot::from_bytes(&V550[..cut]).is_err(), "truncated at {cut}");
    }
    // A memory length prefix far larger than the file must fail cleanly.
    let mut huge = V550[..V550.len() - MEM_BUFFER_SIZE].to_vec();
    let len_at = huge.len() - 8;
    huge[len_at..].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(Snapshot::from_bytes(&huge).is_err());
}

#[test]
fn historical_saves_load_into_the_engine() {
    for (name, fixture) in [("v464", V464), ("v550", V550)] {
        let snap = Snapshot::from_bytes(fixture).expect("decode");
        let mut engine = TamaEngine::new(osc3_loop_rom()).expect("engine init");
        engine.load_snapshot(&snap);
        let s = engine.state().expect("state");
        assert_eq!((s.pc, s.x, s.a, s.np, s.tick_counter), (0x106, 0xF70, 1, 1, 215), "{name}");

        // Emulation continues from the loaded state.
        engine.tick_many(1_000);
        let after = engine.state().expect("state");
        assert!(after.tick_counter > s.tick_counter, "{name}: clock advances");
        assert!((0x106..=0x107).contains(&after.pc), "{name}: still in the loop");

        // Saving again uses the current full-size buffer and round-trips.
        let resaved = engine.save_snapshot();
        assert_eq!(resaved.memory.len(), MEM_BUFFER_SIZE, "{name}");
        let back = Snapshot::from_bytes(&resaved.to_bytes()).expect("decode resave");
        assert_eq!(back.to_bytes(), resaved.to_bytes(), "{name}");
    }
}
