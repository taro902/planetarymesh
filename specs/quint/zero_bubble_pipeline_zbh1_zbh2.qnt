module zero_bubble_pipeline_zbh1_zbh2 {
  pure val STAGES: int = 2
  pure val MICROBATCHES: int = 4
  pure val MAX_INFLIGHT: int = 2

  var f0: int
  var f1: int
  var b0: int
  var b1: int
  var w0: int
  var w1: int

  action init = all {
    f0' = 0,
    f1' = 0,
    b0' = 0,
    b1' = 0,
    w0' = 0,
    w1' = 0,
  }

  action stepF0 = all {
    f0 < MICROBATCHES,
    f0 - w0 < MAX_INFLIGHT,
    f0' = f0 + 1,
    f1' = f1,
    b0' = b0,
    b1' = b1,
    w0' = w0,
    w1' = w1,
  }

  action stepF1 = all {
    f1 < MICROBATCHES,
    f1 < f0,
    f1 - w1 < MAX_INFLIGHT,
    f0' = f0,
    f1' = f1 + 1,
    b0' = b0,
    b1' = b1,
    w0' = w0,
    w1' = w1,
  }

  action stepB1 = all {
    b1 < MICROBATCHES,
    b1 < f1,
    f0' = f0,
    f1' = f1,
    b0' = b0,
    b1' = b1 + 1,
    w0' = w0,
    w1' = w1,
  }

  action stepB0 = all {
    b0 < MICROBATCHES,
    b0 < b1,
    b0 < f0,
    f0' = f0,
    f1' = f1,
    b0' = b0 + 1,
    b1' = b1,
    w0' = w0,
    w1' = w1,
  }

  action stepW0 = all {
    w0 < MICROBATCHES,
    w0 < b0,
    f0' = f0,
    f1' = f1,
    b0' = b0,
    b1' = b1,
    w0' = w0 + 1,
    w1' = w1,
  }

  action stepW1 = all {
    w1 < MICROBATCHES,
    w1 < b1,
    f0' = f0,
    f1' = f1,
    b0' = b0,
    b1' = b1,
    w0' = w0,
    w1' = w1 + 1,
  }

  action stutterDone = all {
    w0 == MICROBATCHES,
    w1 == MICROBATCHES,
    f0' = f0,
    f1' = f1,
    b0' = b0,
    b1' = b1,
    w0' = w0,
    w1' = w1,
  }

  action step = any {
    stepF0,
    stepF1,
    stepB1,
    stepB0,
    stepW0,
    stepW1,
    stutterDone,
  }

  val depInvariant = and {
    f1 <= f0,
    b1 <= f1,
    b0 <= b1,
    b0 <= f0,
    w0 <= b0,
    w1 <= b1,
  }

  val vramBoundedInvariant = and {
    f0 >= w0,
    f1 >= w1,
    f0 - w0 <= MAX_INFLIGHT,
    f1 - w1 <= MAX_INFLIGHT,
  }

  val allInvariants = depInvariant and vramBoundedInvariant
  val invAll = allInvariants
}