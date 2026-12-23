## The base labels `setup` creates on the tracker (#452), by their canonical id (`[[base_labels]]` of regia-core's
## `formats/tracker_v1.toml`, `:` written `-`): the name and the description GitHub shows. In Italian they are format
## v1's, byte for byte, so the owner's tracker, which the prototype reads by name, stays as it is. In English the name
## is the id itself, which regia recognizes in any language. The English names were ratified with the names map on
## 23 December 2026 (#223, #814).

label-type-objective-name = type:objective
label-type-objective-description = A project's Objective issue (it holds the registry)
label-maturity-draft-name = maturity:draft
label-maturity-draft-description = Placeholder: the spec is still to be written
label-maturity-ready-name = maturity:ready
label-maturity-ready-description = Complete spec: runnable once Approved and unblocked
label-parked-name = parked
label-parked-description = Out of the backlog that gets drained: the reason is in a comment
label-session-name = session
label-session-description = The memo proposes a working session with the owner
