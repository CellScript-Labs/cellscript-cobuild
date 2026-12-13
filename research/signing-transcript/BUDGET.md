# Matched digest comparison

For the 62 distinct historical messages using `ckb-default-hash`, compare the
ordinary transaction gather with the personalized transaction operation on
the same compiler revision. Use one span, identical witness values and the
same runner. Preserve the digest and failure verdict in each case.

The target is zero additional guest cycles, ELF bytes, instructions and peak
stack for a statically known default parameter. Record the differences even
when the target is missed. Report unmeasured quantities as unavailable.
Fixture cycles include transaction verification overhead. Other domains
have no matching default operation and are excluded from this comparison.
The evaluation measures the cost of expressing the default domain explicitly.
Resolving a real transaction message and verifying a signature require
additional work outside this measurement.
