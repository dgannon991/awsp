# awsp

`awsp` is an interactive terminal picker for AWS CLI profiles. The interface is
written to stderr, leaving the selected profile on stdout for use in shell
commands and scripts.

## Requirements

- The [AWS CLI](https://docs.aws.amazon.com/cli/latest/userguide/getting-started-install.html)
- At least one configured AWS profile

## Installation

Download the archive for your platform from the
[latest release](https://github.com/dgannon991/awsp/releases/latest), extract it,
and place `awsp` somewhere on your `PATH`.

To build from source:

```shell
cargo build --release
```

The binary will be available at `target/release/awsp`.

## Usage

Run the picker:

```shell
awsp
```

To set the selected profile in your current Bash shell, add this function to
your `~/.bashrc`:

```bash
awsp() {
    if [[ $# -gt 0 ]]; then
        command awsp "$@"
        return
    fi

    local profile
    profile="$(command awsp)" || return

    if [[ -n "$profile" ]]; then
        export AWS_PROFILE="$profile"
        printf 'AWS_PROFILE=%s\n' "$AWS_PROFILE"
    fi
}
```

Reload your shell, then run `awsp`. Calls with arguments are passed directly to
the binary, allowing subcommands such as a future `awsp configure` to run
without changing `AWS_PROFILE`.

### Key bindings

| Key | Action |
| --- | --- |
| `Down` / `j` | Select the next item |
| `Up` / `k` | Select the previous item |
| `g` / `Home` | Select the first item |
| `G` / `End` | Select the last item |
| `Enter` | Confirm the selection |
| `q` / `Esc` | Quit without output |

## Development

Run the same checks used by CI:

```shell
cargo fmt --all --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-targets --all-features --locked
```

This project uses Conventional Commits. Release Please uses `fix:`, `feat:`,
and breaking-change commits to prepare version and changelog pull requests.

## License

Licensed under the [MIT License](LICENSE).
