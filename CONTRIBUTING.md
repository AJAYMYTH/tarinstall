# Contributing

Issues and contributions are welcome once the repository is published.

1. Reproduce the issue with a small, non-sensitive archive or a link to an official publisher.
2. Include Fedora version, Python version, tarinstall version, command and relevant output.
3. Keep tests isolated; do not install untrusted packages or run privileged code in CI.
4. Submit focused changes with regression tests.

Run:
```bash
bash -n tarinstall
python3 -m unittest discover -s tests -v
```

Do not commit downloaded applications, passwords, tokens, personal configurations or system dumps.
