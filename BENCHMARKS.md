# Cordforge local benchmarks

![Median time in nanoseconds per operation](docs/timings.svg)

These are local CPU timings for two specific operations. They exclude networking, Gateway traffic, server latency, audio playback and Redis. Lower is better.

| Operation | 0.1.0 ns/op | 0.3.0 ns/op | Speedup |
| --- | ---: | ---: | ---: |
| Construct a GET message request | 138 | 78 | 1.77× |
| Build, validate and wrap an ephemeral V2 card | 4,775 | 1,740 | 2.74× |

### Reproduction

Run `cargo bench --locked --no-default-features --bench speed`. The same harness was copied into the original 0.1.0 source archive, with the speed bench declared in its Cargo.toml and harness set to false. Both builds used optimized Cargo bench profiles on the same Linux x86_64 host with rustc 1.100.1 and AMD EPYC 9V45. The harness uses black_box, includes drops and takes the median of 11 batches. Each batch builds 150,000 routes or 15,000 cards. We ran each binary three times, alternating versions, and report the median of those three medians.

| Run | Route 0.1.0 | Route 0.3.0 | Card 0.1.0 | Card 0.3.0 |
| --- | ---: | ---: | ---: | ---: |
| 1 | 135 | 78 | 4775 | 1540 |
| 2 | 138 | 64 | 4650 | 1740 |
| 3 | 145 | 94 | 5114 | 1885 |

The request builder borrows path segments during formatting and shares HTTP state through one Arc. The card builders transfer ownership of child arrays and borrow IDs for validation. No comparison to discord.js or other libraries was performed. Re-run the harness on your deployment hardware before making capacity decisions.
