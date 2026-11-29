//! Tests for the selftest runtime gate shared by headless and GUI modes.

#[cfg(test)]
mod tests {
    use crate::core::selftest::core_telemetry_ok;
    use crate::core::SystemSnapshot;
    use crate::modules::cpu::model::CpuSnapshot;
    use crate::modules::memory::model::MemorySnapshot;

    fn snap(cpu: bool, memory: bool) -> SystemSnapshot {
        SystemSnapshot::new_with_jitter(
            10,
            1.0,
            memory.then(MemorySnapshot::default),
            cpu.then(CpuSnapshot::default),
            0,
        )
    }

    #[test]
    fn both_cpu_and_memory_telemetry_are_required() {
        assert!(core_telemetry_ok(&snap(true, true)).is_ok());
        let missing_mem = core_telemetry_ok(&snap(true, false)).unwrap_err();
        assert!(missing_mem.contains("memory"), "{missing_mem}");
        let missing_cpu = core_telemetry_ok(&snap(false, true)).unwrap_err();
        assert!(missing_cpu.contains("CPU"), "{missing_cpu}");
        let missing_both = core_telemetry_ok(&snap(false, false)).unwrap_err();
        assert!(missing_both.contains("CPU"), "CPU is checked first: {missing_both}");
    }

    #[test]
    fn non_finite_rates_fail_the_self_test() {
        let mut storage = snap(true, true);
        storage.storage.read_mb_s = f32::NAN;
        assert!(core_telemetry_ok(&storage).is_err());

        let mut network = snap(true, true);
        network.network.tx_mbps = f32::INFINITY;
        assert!(core_telemetry_ok(&network).is_err());
    }
}
