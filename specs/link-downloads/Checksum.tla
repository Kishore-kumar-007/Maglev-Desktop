--------------------------- MODULE Checksum ---------------------------
EXTENDS Naturals
VARIABLES phase, generation, worker, published, matches
vars == <<phase, generation, worker, published, matches>>
Init == /\ phase = "part" /\ generation = 0 /\ worker = 0
        /\ published = FALSE /\ matches \in BOOLEAN
Begin == /\ phase = "part" /\ phase' = "checking" /\ worker' = generation
         /\ UNCHANGED <<generation, published, matches>>
Stop == /\ phase = "checking" /\ generation < 2 /\ generation' = generation + 1
        /\ phase' \in {"paused","part"} /\ UNCHANGED <<worker, published, matches>>
Resume == /\ phase = "paused" /\ phase' = "part"
          /\ UNCHANGED <<generation, worker, published, matches>>
Commit == /\ phase = "checking" /\ worker = generation
          /\ phase' = IF matches THEN "done" ELSE "mismatch"
          /\ published' = matches /\ UNCHANGED <<generation, worker, matches>>
Spec == Init /\ [][Begin \/ Stop \/ Resume \/ Commit]_vars
Safe == published => (phase = "done" /\ matches /\ worker = generation)
Retained == phase = "mismatch" => ~published
=======================================================================
