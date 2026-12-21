use pm_abi::sab_ext_cl13_cl16::{
    FLIGHT_RECORDER_BYTE_START, FLIGHT_RECORDER_BYTES, SAB_CL13_MAGIC, SAB_CL16_MAGIC,
    SAB_EXT_VERSION, SabCacheLineWords, read_cl_line, verify_cl13_cl16_geometry, write_cl_line,
};

const FLIGHT_CAPACITY: usize = 16_384;
const EVENT_WORDS: usize = 16;

pub fn run_scenario() -> Result<(), &'static str> {
    if !verify_cl13_cl16_geometry() {
        return Err("sab geometry invalid");
    }
    let flight_word_start = FLIGHT_RECORDER_BYTE_START / 4;
    let flight_total_words = FLIGHT_RECORDER_BYTES / 4;
    let mut sab = vec![0i32; flight_word_start + flight_total_words];

    let mut c13 = SabCacheLineWords::zeroed(SAB_CL13_MAGIC, SAB_EXT_VERSION);
    c13.words[2] = 8;
    let mut c16 = SabCacheLineWords::zeroed(SAB_CL16_MAGIC, SAB_EXT_VERSION);
    c16.words[2] = 3;
    write_cl_line(&mut sab, 13, &c13).map_err(|_| "write c13")?;
    write_cl_line(&mut sab, 16, &c16).map_err(|_| "write c16")?;

    let total_frames = 20_000usize;
    let mut seq = 1usize;
    while seq <= total_frames {
        let slot = seq % FLIGHT_CAPACITY;
        let base = flight_word_start + slot * EVENT_WORDS;
        sab[base] = seq as i32;
        sab[base + 3] = if seq == 19_500 { 2 } else { 1 };
        sab[base + 4] = if seq == 19_500 { 3 } else { 0 };
        sab[base + 10] = 265;
        sab[base + 11] = 16_384;
        seq += 1;
    }

    if read_cl_line(&sab, 13).map_err(|_| "read c13")? != c13 {
        return Err("flight recorder wraparound corrupted CL13");
    }
    if read_cl_line(&sab, 16).map_err(|_| "read c16")? != c16 {
        return Err("flight recorder wraparound corrupted CL16");
    }

    let head_slot = total_frames % FLIGHT_CAPACITY;
    let mut found_incident = false;
    let mut back = 1usize;
    while back <= FLIGHT_CAPACITY {
        let slot = (head_slot + FLIGHT_CAPACITY - (back % FLIGHT_CAPACITY)) % FLIGHT_CAPACITY;
        let base = flight_word_start + slot * EVENT_WORDS;
        if sab[base] == 19_500 && sab[base + 3] == 2 && sab[base + 4] == 3 {
            found_incident = true;
            break;
        }
        back += 1;
    }
    if !found_incident {
        return Err("backward scrub failed to recover critical incident after wraparound");
    }
    Ok(())
}

#[test]
fn fmea_p8_flight_recorder_wraparound_integrity() -> Result<(), &'static str> {
    run_scenario()
}