---------------------------- MODULE LostJob ----------------------------
(* A lost job is run on: ADR 0022's "A job is lost only until another     *)
(* runner takes a job". Each job submitted spawns a runner that wants it; *)
(* a runner claims, under the job table's lock, the job it wants, else    *)
(* the oldest queued or lost one, while the running ones leave room under *)
(* the cap (job_to_take); runs it; and claims again until none is left    *)
(* to it (Jobs::run). A runner can be killed at any point; its job's      *)
(* lease then lapses, and the job is lost: still `running` in the store,  *)
(* no runner's, and not counted against the cap.                          *)
EXTENDS Naturals, FiniteSets

CONSTANTS N,    \* jobs, each with the runner spawned for it: 1..N
          Cap   \* how many may run at once

Jobs == 1..N
Runners == 1..N
None == 0

VARIABLES
    status,   \* a job's row: "new" (not submitted), "queued", "running", "done"
    lapsed,   \* its lease has passed: no live runner beats it
    holder,   \* the runner whose attempt it is (the attempt fences others), or None
    phase,    \* a runner: "unborn", "claiming", "running", "dead", "exited"
    wanted,   \* the job a runner was spawned for, until it claims once
    job,      \* the job a running runner runs, or None
    stranded  \* the lost jobs a runner left when it exited with room under the cap

vars == <<status, lapsed, holder, phase, wanted, job, stranded>>

Lost(j) == status[j] = "running" /\ lapsed[j]
Takeable(j) == status[j] = "queued" \/ Lost(j)
\* A lost job is no runner's: it does not count against the cap.
Live == {j \in Jobs : status[j] = "running" /\ ~lapsed[j]}
\* The promise's own count of room under the cap, written apart from the
\* code's so a broken ToTake is caught: the running rows whose lease holds.
\* A killed runner's job fills the cap until its lease passes, so a runner
\* may then exit with a lost job left; the next job submitted, `job resume`
\* or a `serve` that starts runs it (ADR 0022).
Leased == {j \in Jobs : status[j] = "running" /\ ~lapsed[j]}
Oldest(S) == CHOOSE j \in S : \A k \in S : j <= k

\* job_to_take: the wanted job if takeable, else the oldest takeable one,
\* none while the live ones fill the cap.
ToTake(r) ==
    IF Cardinality(Live) >= Cap THEN None
    ELSE IF wanted[r] # None /\ Takeable(wanted[r]) THEN wanted[r]
    ELSE IF \E j \in Jobs : Takeable(j) THEN Oldest({j \in Jobs : Takeable(j)})
    ELSE None

Init ==
    /\ status = [j \in Jobs |-> "new"]
    /\ lapsed = [j \in Jobs |-> FALSE]
    /\ holder = [j \in Jobs |-> None]
    /\ phase = [r \in Runners |-> "unborn"]
    /\ wanted = [r \in Runners |-> None]
    /\ job = [r \in Runners |-> None]
    /\ stranded = [r \in Runners |-> {}]

\* Jobs::submit: the job is queued, oldest first, and its runner spawned.
Submit(j) ==
    /\ status[j] = "new"
    /\ \A k \in Jobs : k < j => status[k] # "new"
    /\ status' = [status EXCEPT ![j] = "queued"]
    /\ phase' = [phase EXCEPT ![j] = "claiming"]
    /\ wanted' = [wanted EXCEPT ![j] = j]
    /\ UNCHANGED <<lapsed, holder, job, stranded>>

\* Jobs::claim, one transaction: take a job, or exit with none to take.
Claim(r) ==
    /\ phase[r] = "claiming"
    /\ LET c == ToTake(r) IN
       IF c = None
       THEN /\ phase' = [phase EXCEPT ![r] = "exited"]
            /\ stranded' = [stranded EXCEPT ![r] =
                   IF Cardinality(Leased) < Cap THEN {j \in Jobs : Lost(j)} ELSE {}]
            /\ UNCHANGED <<status, lapsed, holder, wanted, job>>
       ELSE /\ status' = [status EXCEPT ![c] = "running"]
            /\ lapsed' = [lapsed EXCEPT ![c] = FALSE]
            /\ holder' = [holder EXCEPT ![c] = r]
            /\ phase' = [phase EXCEPT ![r] = "running"]
            /\ job' = [job EXCEPT ![r] = c]
            /\ UNCHANGED stranded
    /\ wanted' = [wanted EXCEPT ![r] = None]

\* Jobs::finish: the job ends, unless another runner has taken it since;
\* the runner claims again.
Finish(r) ==
    /\ phase[r] = "running"
    /\ LET j == job[r] IN
       /\ status' = IF holder[j] = r THEN [status EXCEPT ![j] = "done"] ELSE status
       /\ holder' = IF holder[j] = r THEN [holder EXCEPT ![j] = None] ELSE holder
    /\ phase' = [phase EXCEPT ![r] = "claiming"]
    /\ job' = [job EXCEPT ![r] = None]
    /\ UNCHANGED <<lapsed, wanted, stranded>>

\* A fault: the runner is killed, mid-step or between claims.
Kill(r) ==
    /\ phase[r] \in {"claiming", "running"}
    /\ phase' = [phase EXCEPT ![r] = "dead"]
    /\ UNCHANGED <<status, lapsed, holder, wanted, job, stranded>>

\* No beat comes from a dead runner, so its job's lease passes: the job is lost.
Lapse(j) ==
    /\ status[j] = "running" /\ ~lapsed[j]
    /\ phase[holder[j]] = "dead"
    /\ lapsed' = [lapsed EXCEPT ![j] = TRUE]
    /\ UNCHANGED <<status, holder, phase, wanted, job, stranded>>

Next ==
    \/ \E j \in Jobs : Submit(j) \/ Lapse(j)
    \/ \E r \in Runners : Claim(r) \/ Finish(r) \/ Kill(r)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ status \in [Jobs -> {"new", "queued", "running", "done"}]
    /\ lapsed \in [Jobs -> BOOLEAN]
    /\ holder \in [Jobs -> Runners \cup {None}]
    /\ phase \in [Runners -> {"unborn", "claiming", "running", "dead", "exited"}]

\* The promise: no runner leaves a lost job behind while the cap has room
\* for it; it takes it on (or the lost job is only behind the live ones,
\* whose runners claim again as they end).
ALostJobIsRunOn == \A r \in Runners : stranded[r] = {}
=============================================================================
