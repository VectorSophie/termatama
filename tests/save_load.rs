//! Save/load round-trip of the emulator state.
//!
//! Uses a tiny hand-written E0C6S46 program (no ROM dump required) that
//! switches the CPU clock to OSC3 and then loops incrementing A. The clock
//! source lives in an I/O register, so this checks that a snapshot carries the
//! whole memory buffer and that loading it puts the CPU back on the same clock.
//!
//! tamalib keeps its state in C globals, so everything runs in a single test.

use termatama::TamaEngine;

fn osc3_loop_rom() -> Vec<u16> {
    let mut rom = vec![0u16; 4096];
    let program: [u16; 8] = [
        0xE0F, // 0x100: LD  A, #0xF
        0xE80, // 0x101: LD  XP, A
        0xB70, // 0x102: LD  X, #0x70      -> X = 0xF70 (CPU/OSC3 control)
        0xE08, // 0x103: LD  A, #0x8
        0xEC8, // 0x104: LD  MX, A         -> switch CPU clock to OSC3
        0xE00, // 0x105: LD  A, #0x0
        0xC01, // 0x106: ADD A, #0x1
        0x006, // 0x107: JP  0x06          -> loop
    ];
    rom[0x100..0x100 + program.len()].copy_from_slice(&program);
    rom
}

#[test]
fn snapshot_roundtrip_restores_registers_and_cpu_clock() {
    const WARMUP: usize = 1_000;
    const AFTER: usize = 10_000;

    // Reference run: warm up, snapshot, keep going.
    let mut engine = TamaEngine::new(osc3_loop_rom()).expect("engine init");
    engine.tick_many(WARMUP);
    let snapshot = engine.save_snapshot();
    let saved = engine.state().expect("state");
    engine.tick_many(AFTER);
    let reference = engine.state().expect("state");
    let reference_ticks = reference.tick_counter - saved.tick_counter;
    drop(engine);

    // Fresh engine (CPU reset back to OSC1), then restore the snapshot.
    let mut engine = TamaEngine::new(osc3_loop_rom()).expect("engine re-init");
    engine.load_snapshot(&snapshot);
    let loaded = engine.state().expect("state");
    assert_eq!(
        (loaded.pc, loaded.x, loaded.y, loaded.a, loaded.b, loaded.np, loaded.sp),
        (saved.pc, saved.x, saved.y, saved.a, saved.b, saved.np, saved.sp),
        "registers restored"
    );
    assert_eq!(loaded.tick_counter, saved.tick_counter, "tick counter restored");

    // Re-saving right after a load yields an identical snapshot.
    let resaved = engine.save_snapshot();
    assert_eq!(resaved.memory, snapshot.memory, "memory restored");
    assert_eq!(resaved.flags, snapshot.flags, "flags restored");

    // Emulation continues from the restored point at the restored clock speed.
    engine.tick_many(AFTER);
    let resumed = engine.state().expect("state");
    let resumed_ticks = resumed.tick_counter - loaded.tick_counter;
    assert_eq!((resumed.pc, resumed.a), (reference.pc, reference.a), "execution continues identically");
    assert!(
        resumed_ticks.abs_diff(reference_ticks) <= 1,
        "CPU clock restored: {resumed_ticks} ticks after load vs {reference_ticks} without reload"
    );
}
