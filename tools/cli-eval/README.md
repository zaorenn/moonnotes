# Evaluating `moonnotes` with agents

Measures whether agents can use the CLI from its guide alone: each agent
gets `moonnotes skill`, the seven tasks in `tasks.md` and a library of its own,
and `check.py` then reads what it left behind. Results and what changed
because of them are in [docs/design/CLI.md](../../docs/design/CLI.md#评估).

```sh
cargo build --release -p moonnotes_cli
tools/cli-eval/build.sh /tmp/quiet-eval/haiku/lib
```

Give each agent a wrapper so that it can only reach its own library:

```sh
printf '#!/bin/sh\nexport MOONNOTES_HOME=%s\nexec %s "$@"\n' /tmp/quiet-eval/haiku/lib "$PWD/target/release/moonnotes" > /tmp/quiet-eval/haiku/moonnotes
chmod +x /tmp/quiet-eval/haiku/moonnotes
```

Prompt each agent with `tasks.md`, giving the wrapper as MOONNOTES and a scratch
folder as WORKDIR. Ask for the final report the file describes. Then:

```sh
python3 tools/cli-eval/check.py /tmp/quiet-eval/*/lib
```

The last check, mentions in task 7, is a bonus: the task asks only for a list of the new documents.
