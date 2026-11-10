+++
schema_version = 1
key = "bounds"
area = "pbqp"
title = "S5a: ordering and soft arc consistency"
+++
# S5a: ordering and soft arc consistency

## Objective

Close most of the measured gap to toulbar2 with conflict-weighted variable ordering, FDAC and EDAC, then choose and promote the default exact configuration by measurement on both tracks.

## Boundaries

- Every new propagation step is an EPT or a sound prune, so i64 certificates keep checking (D9, D16).
- Earlier configuration ids keep their meaning; a new default is a new id.
- DEE, VAC, HBFS and parallel search are later stages (S5b, S3).
