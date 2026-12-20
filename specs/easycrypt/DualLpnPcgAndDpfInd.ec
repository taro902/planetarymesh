require import AllCore Int Distr DBool Real.

type seed.
type pcg_out.

op d_seed : seed distr.
op d_out : pcg_out distr.
op lpn_expand : seed -> pcg_out.
op dpf_mask : pcg_out -> pcg_out -> pcg_out.

op adv_real_hybrid (p_real p_hyb : real) : real = `|p_real - p_hyb|.
op adv_hybrid_ideal (p_hyb p_ideal : real) : real = `|p_hyb - p_ideal|.
op adv_real_ideal (p_real p_ideal : real) : real = `|p_real - p_ideal|.

module type DpfAdv = {
  proc choose() : bool * bool
  proc guess(share : bool) : bool
}.

module DpfShareGame (A : DpfAdv) = {
  proc real_left() : bool = {
    var m0, m1, r, share, g : bool;
    (m0, m1) <@ A.choose();
    r <$ dbool;
    share <- m0 ^^ r;
    g <@ A.guess(share);
    return g;
  }

  proc real_right() : bool = {
    var m0, m1, r, share, g : bool;
    (m0, m1) <@ A.choose();
    r <$ dbool;
    share <- m1 ^^ r;
    g <@ A.guess(share);
    return g;
  }

  proc ideal() : bool = {
    var m0, m1, r, g : bool;
    (m0, m1) <@ A.choose();
    r <$ dbool;
    g <@ A.guess(r);
    return g;
  }
}.

module type PcgAdv = {
  proc dist(y : pcg_out) : bool
}.

module GReal (A : PcgAdv) = {
  proc main(pad : pcg_out) : bool = {
    var s : seed;
    var y : pcg_out;
    var b : bool;
    s <$ d_seed;
    y <- dpf_mask (lpn_expand s) pad;
    b <@ A.dist(y);
    return b;
  }
}.

module GHybridLpn (A : PcgAdv) = {
  proc main(pad : pcg_out) : bool = {
    var r : pcg_out;
    var y : pcg_out;
    var b : bool;
    r <$ d_out;
    y <- dpf_mask r pad;
    b <@ A.dist(y);
    return b;
  }
}.

module GIdeal (A : PcgAdv) = {
  proc main(pad : pcg_out) : bool = {
    var r : pcg_out;
    var b : bool;
    r <$ d_out;
    b <@ A.dist(r);
    return b;
  }
}.

lemma dpf_share_left_hiding (A <: DpfAdv) :
  equiv [DpfShareGame(A).real_left ~ DpfShareGame(A).ideal :
           ={glob A} ==> ={res}].
proof.
  proc.
  call (_ : true).
  wp.
  rnd (fun (x : bool) => m0{1} ^^ x).
  call (_ : true).
  skip; progress; smt(dbool1E dbool_fu).
qed.

lemma dpf_share_right_hiding (A <: DpfAdv) :
  equiv [DpfShareGame(A).real_right ~ DpfShareGame(A).ideal :
           ={glob A} ==> ={res}].
proof.
  proc.
  call (_ : true).
  wp.
  rnd (fun (x : bool) => m1{1} ^^ x).
  call (_ : true).
  skip; progress; smt(dbool1E dbool_fu).
qed.

lemma dpf_share_left_pr (A <: DpfAdv) &m :
  Pr[DpfShareGame(A).real_left() @ &m : res] =
  Pr[DpfShareGame(A).ideal() @ &m : res].
proof.
  by byequiv (dpf_share_left_hiding A).
qed.

lemma dpf_share_right_pr (A <: DpfAdv) &m :
  Pr[DpfShareGame(A).real_right() @ &m : res] =
  Pr[DpfShareGame(A).ideal() @ &m : res].
proof.
  by byequiv (dpf_share_right_hiding A).
qed.

lemma dpf_share_indistinguishable (A <: DpfAdv) &m :
  Pr[DpfShareGame(A).real_left() @ &m : res] =
  Pr[DpfShareGame(A).real_right() @ &m : res].
proof.
  by rewrite (dpf_share_left_pr A &m) -(dpf_share_right_pr A &m).
qed.

lemma dpf_share_adv_zero (A <: DpfAdv) &m :
  adv_real_ideal
    Pr[DpfShareGame(A).real_left() @ &m : res]
    Pr[DpfShareGame(A).real_right() @ &m : res] = 0%r.
proof.
  rewrite /adv_real_ideal (dpf_share_indistinguishable A &m).
  smt().
qed.

lemma real_vs_ideal_bound (A <: PcgAdv) (pad : pcg_out) &m :
  adv_real_ideal
    Pr[GReal(A).main(pad) @ &m : res]
    Pr[GIdeal(A).main(pad) @ &m : res] <=
  adv_real_hybrid
    Pr[GReal(A).main(pad) @ &m : res]
    Pr[GHybridLpn(A).main(pad) @ &m : res] +
  adv_hybrid_ideal
    Pr[GHybridLpn(A).main(pad) @ &m : res]
    Pr[GIdeal(A).main(pad) @ &m : res].
proof.
  rewrite /adv_real_ideal /adv_real_hybrid /adv_hybrid_ideal.
  smt().
qed.

lemma pcg_eps_composition (p_real p_hyb p_ideal eps_lpn eps_dpf : real) :
  adv_real_hybrid p_real p_hyb <= eps_lpn =>
  adv_hybrid_ideal p_hyb p_ideal <= eps_dpf =>
  adv_real_ideal p_real p_ideal <= eps_lpn + eps_dpf.
proof.
  rewrite /adv_real_hybrid /adv_hybrid_ideal /adv_real_ideal.
  smt().
qed.

lemma dual_lpn_pcg_with_perfect_dpf (p_real p_hyb p_ideal eps_lpn : real) :
  adv_real_hybrid p_real p_hyb <= eps_lpn =>
  adv_hybrid_ideal p_hyb p_ideal = 0%r =>
  adv_real_ideal p_real p_ideal <= eps_lpn.
proof.
  rewrite /adv_real_hybrid /adv_hybrid_ideal /adv_real_ideal.
  smt().
qed.

lemma game_hop_three_bound (p0 p1 p2 p3 : real) :
  `|p0 - p3| <= `|p0 - p1| + `|p1 - p2| + `|p2 - p3|.
proof.
  smt().
qed.
