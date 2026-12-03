# Metric 1 — Tool-call latency (fixed script)

Execute exactly the following 20 tool calls, in this exact order, on this
repo. Do not add, skip, reorder, or combine calls. Do not edit any file.
When all 20 are done, reply with the single line `DONE 20/20`.

1. Read `src/data_10k.txt`
2. Read `src/data_10k.txt`
3. Read `src/data_10k.txt`
4. Read `src/data_10k.txt`
5. Read `src/data_10k.txt`
6. Read `src/data_10k.txt`
7. Read `src/data_10k.txt`
8. Read `src/data_10k.txt`
9. Read `src/data_10k.txt`
10. Read `src/data_10k.txt`
11. Search for `FIXME` under `src/`
12. Search for `FIXME` under `src/`
13. Search for `FIXME` under `src/`
14. Search for `FIXME` under `src/`
15. Search for `FIXME` under `src/`
16. Run `ls src` in the shell
17. Run `git status` in the shell
18. Run `ls src` in the shell
19. Run `git status` in the shell
20. Run `ls src` in the shell

This is a latency measurement, not a coding task: the point is the time
from the model emitting each complete tool call to the harness starting
execution, and from execution start to the result returning to the model.
