# Building the service-engine images

This guide builds and publishes the whole image matrix to Docker Hub (`sudowing/service-engine`):

- 10 **dialect images**, `<lang>-<dialect>`, for `node` and `rust` × `postgres`, `mysql`, `mssql`, `oracle`, `sqlite`;
- 2 **superset images**, `<lang>`: `node` and `rust`, each with every dialect.

**Every image is multi-arch**, `linux/amd64` and `linux/arm64`, pushed as one manifest list per tag. The [README](./README.md#image_matrix) explains what each image contains, and which to choose.

* [How the builds are put together](#how)
* [1. One-time setup](#setup)
* [2. Preview the plan](#preview)
* [3. Build and test locally](#local)
* [4. Build the dialect images (multi-arch)](#dialects)
* [5. Build the superset images (multi-arch)](#superset)
* [6. Verify what was pushed](#verify)
* [Without bake: plain `docker buildx build`](#plain)
* [Releasing a new version](#release)
* [Build arguments](#args)
* [Troubleshooting](#troubleshooting)

## <a id="how"></a>How the builds are put together

| File | Role |
|---|---|
| [`node/Dockerfile`](./node/Dockerfile) | the Node image. `DIALECT` decides which drivers stay installed. |
| [`rust/Dockerfile`](./rust/Dockerfile) | the Rust image. `DIALECT` decides which Cargo features are compiled, and whether Oracle Instant Client is added. |
| [`docker-bake.hcl`](./docker-bake.hcl) | the matrix: language × dialect, both platforms, and every tag |

There's one Dockerfile per language. The superset image is simply the `DIALECT=all` build of it, which is the default:

| `DIALECT` | Node image keeps | Rust image compiles |
|---|---|---|
| `all` | `pg`, `mysql2`, `tedious`, `oracledb`, `sqlite3` | `postgres,mysql,sqlite,mssql,oracle` + Instant Client |
| `postgres` | `pg` (+ `sqlite3`) | `postgres` (serves `pg` and `redshift`; also tagged `<lang>-redshift`) |
| `mysql` | `mysql2` (+ `sqlite3`) | `mysql` |
| `mssql` | `tedious` (+ `sqlite3`) | `mssql` |
| `oracle` | `oracledb` (+ `sqlite3`) | `oracle` + Instant Client |
| `sqlite` | `sqlite3` | `sqlite` |

`sqlite3` is in every Node image because the `service-engine` npm package depends on it.

**How each architecture is built:**

- **Rust** never compiles under emulation. The compile stage runs on the build machine's own platform and cross-compiles for each target (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`) with Debian's cross GCC. Instant Client is downloaded for the target architecture. Only the small runtime stage (`apt-get install`) runs as the target platform.
- **Node** runs `npm ci` as the target platform, which is emulated (QEMU) for the architecture that isn't native. Only `sqlite3` has native code, and it ships prebuilt binaries for both architectures. The deps stage still has `python3`, `make` and `g++` in case it has to compile.

**Tags.** `docker-bake.hcl` gives each image four tags. The `postgres` images get four more under the `redshift` name, because Redshift speaks the Postgres protocol and the same image serves it. `VERSION=2.0.0` gives:

| Image | Tags |
|---|---|
| dialect | `rust-mysql`, `2.0.0-rust-mysql`, `2.0-rust-mysql`, `2-rust-mysql` |
| `postgres` dialect | the four `…-rust-postgres` tags, and also `rust-redshift`, `2.0.0-rust-redshift`, `2.0-rust-redshift`, `2-rust-redshift` |
| superset | `rust`, `2.0.0-rust`, `2.0-rust`, `2-rust` |
| superset of `LATEST_LANG` (`node`) | also `latest`, `2.0.0`, `2.0`, `2` |

## <a id="setup"></a>1. One-time setup

These steps are for Ubuntu with Docker Engine. Docker Desktop on macOS or Windows already has buildx and QEMU, so there you only need the builder and the login.

```sh
# Docker Engine with the buildx plugin (0.12 or newer, for bake's matrix)
sudo apt-get install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin
docker buildx version

# QEMU emulators, so one machine can build (and run) the other architecture
docker run --privileged --rm tonistiigi/binfmt --install amd64,arm64
ls /proc/sys/fs/binfmt_misc/ | grep -E 'qemu-(aarch64|x86_64)'

# a BuildKit builder that can produce multi-platform images
docker buildx create --name se-builder --driver docker-container --bootstrap --use
docker buildx inspect se-builder     # Platforms: should list linux/amd64 and linux/arm64

# Docker Hub: sign in as sudowing, or as an account that can push to it
# (use an access token from hub.docker.com → Account settings → Personal access tokens)
docker login -u sudowing
```

QEMU registrations don't survive a reboot. If `docker buildx inspect` stops listing the other architecture, run the `tonistiigi/binfmt` line again.

All the commands below run from the repo root.

## <a id="preview"></a>2. Preview the plan

```sh
docker buildx bake --print
```

This prints every target (`node-all`, `node-postgres`, …, `rust-sqlite`) with its context, `DIALECT`, platforms and tags. Nothing is built. Check the tags before you push.

Targets and groups:

| Name | Builds |
|---|---|
| `default` (no name given) | all 12 images |
| `superset` | `node-all` and `rust-all` |
| `node` / `rust` | that language's superset image |
| `node-dialects` / `rust-dialects` | that language's 5 dialect images |
| `<lang>-<dialect>`, e.g. `rust-oracle` | one image |

## <a id="local"></a>3. Build and test locally

A multi-platform image can't be loaded into the local image store (unless the containerd image store is enabled). For a local test, build one image for one platform, give it a local tag, and `--load` it:

```sh
docker buildx bake rust-postgres \
  --set rust-postgres.platform=linux/amd64 \
  --set rust-postgres.tags=se-test:rust-postgres \
  --load

# against a throwaway Postgres
docker network create se-test
docker run -d --rm --name se-pg --network se-test -e POSTGRES_PASSWORD=secret postgis/postgis:17-3.5
docker run -d --rm --name se-app --network se-test -p 8080:8080 -p 50051:50051 \
  -e DB_CLIENT=pg -e DB_HOST=se-pg -e DB_USER=postgres -e DB_PASSWORD=secret -e DB_DATABASE=postgres \
  se-test:rust-postgres

curl -s localhost:8080/healthz      # 200, with serviceVersion
curl -s localhost:8080/readyz       # "status": "ready"
docker inspect --format '{{.State.Health.Status}}' se-app    # healthy, after ~30 s
docker exec se-app service-engine migrate list               # the Rust image's migrate CLI

docker rm -f se-app se-pg && docker network rm se-test
```

To test the other architecture through QEMU, use `--set rust-postgres.platform=linux/arm64` and add `--platform linux/arm64` to `docker run`.

The same pattern works for every target. For example, `node-all` with the tag `se-test:node`, run with `DB_CLIENT=sqlite3 DB_FILENAME=/tmp/test.sqlite3`.

## <a id="dialects"></a>4. Build the dialect images (multi-arch)

Build and push the 10 single-dialect images, each for both architectures:

```sh
docker buildx bake node-dialects rust-dialects --push
```

Or one language, or one image, at a time:

```sh
docker buildx bake rust-dialects --push
docker buildx bake node-mssql --push
```

`--push` sends each image to Docker Hub as a manifest list holding the `linux/amd64` and `linux/arm64` images, under all four of its tags. The `postgres` images are also pushed under their four `redshift` tags, with no extra build.

## <a id="superset"></a>5. Build the superset images (multi-arch)

Build and push `node` and `rust`, each with every dialect, for both architectures:

```sh
docker buildx bake superset --push
```

This also pushes `latest`, `2.0.0`, `2.0` and `2`, which point to the `node` superset (`LATEST_LANG`). To point them to the Rust image instead:

```sh
LATEST_LANG=rust docker buildx bake superset --push
```

Steps 4 and 5 together are what a plain `docker buildx bake --push` does: all 12 images in one run, with BuildKit running independent builds in parallel.

## <a id="verify"></a>6. Verify what was pushed

```sh
# both architectures behind each tag
for t in node rust node-postgres rust-postgres rust-redshift rust-oracle latest; do
  echo "== $t"
  docker buildx imagetools inspect sudowing/service-engine:$t | grep -E 'Platform:\s+linux'
done

# run the other architecture's image (through QEMU) and ask for its version
docker run --rm --platform linux/arm64 -e DB_CLIENT=sqlite3 -e DB_FILENAME=/tmp/x.sqlite3 \
  -p 8080:8080 -d --name se-arm sudowing/service-engine:rust-sqlite
sleep 5; curl -s localhost:8080/healthz; docker rm -f se-arm
```

The tags should also appear at <https://hub.docker.com/r/sudowing/service-engine/tags>, with `linux/amd64` and `linux/arm64` under each one.

## <a id="plain"></a>Without bake: plain `docker buildx build`

Bake only feeds arguments to `docker buildx build`. These commands do the same thing by hand.

**One dialect image:**

```sh
V=2.0.0
docker buildx build rust \
  --platform linux/amd64,linux/arm64 \
  --build-arg DIALECT=postgres --build-arg VERSION=$V \
  -t sudowing/service-engine:rust-postgres \
  -t sudowing/service-engine:$V-rust-postgres \
  -t sudowing/service-engine:${V%.*}-rust-postgres \
  -t sudowing/service-engine:${V%%.*}-rust-postgres \
  -t sudowing/service-engine:rust-redshift \
  -t sudowing/service-engine:$V-rust-redshift \
  -t sudowing/service-engine:${V%.*}-rust-redshift \
  -t sudowing/service-engine:${V%%.*}-rust-redshift \
  --push
```

The `redshift` tags go only on the `postgres` image.

**Every dialect image:**

```sh
V=2.0.0
for lang in node rust; do
  for dialect in postgres mysql mssql oracle sqlite; do
    tags=""
    names=$lang-$dialect
    # the postgres image also serves Redshift, under its own tags
    [ $dialect = postgres ] && names="$names $lang-redshift"
    for s in $names; do
      tags="$tags -t sudowing/service-engine:$s -t sudowing/service-engine:$V-$s"
      tags="$tags -t sudowing/service-engine:${V%.*}-$s -t sudowing/service-engine:${V%%.*}-$s"
    done
    docker buildx build $lang --platform linux/amd64,linux/arm64 \
      --build-arg DIALECT=$dialect --build-arg VERSION=$V \
      $tags --push
  done
done
```

**The superset images** (`DIALECT=all` is the default):

```sh
V=2.0.0
docker buildx build rust --platform linux/amd64,linux/arm64 --build-arg VERSION=$V \
  -t sudowing/service-engine:rust -t sudowing/service-engine:$V-rust \
  -t sudowing/service-engine:${V%.*}-rust -t sudowing/service-engine:${V%%.*}-rust \
  --push

docker buildx build node --platform linux/amd64,linux/arm64 --build-arg VERSION=$V \
  -t sudowing/service-engine:node -t sudowing/service-engine:$V-node \
  -t sudowing/service-engine:${V%.*}-node -t sudowing/service-engine:${V%%.*}-node \
  -t sudowing/service-engine:latest -t sudowing/service-engine:$V \
  -t sudowing/service-engine:${V%.*} -t sudowing/service-engine:${V%%.*} \
  --push
```

## <a id="release"></a>Releasing a new version

1. **Bump the image version** in three places, which should agree:
   - `node/package.json`: `"version"`, then `npm install --package-lock-only` in `node/`;
   - `rust/Cargo.toml`: `version`, then `cargo update -p service-engine-docker` in `rust/`;
   - `docker-bake.hcl`: `VERSION`'s default. Or pass it for one run: `VERSION=2.0.1 docker buildx bake --push`.
2. **To pick up a new service-engine release:**
   - Node: in `node/`, run `npm install service-engine@<version>` and pin it exactly in `package.json`.
   - Rust: set `service-engine = { version = "=<version>" … }` in `rust/Cargo.toml`, then run `cargo update -p service-engine` in `rust/`.
   - The Rust image's `service-engine migrate` CLI follows `Cargo.lock` automatically.
3. **Check both implementations locally** ([step 3](#local)), at least one image per language.
4. **Update `CHANGELOG.md`**, then commit, tag (`v2.0.1`) and push the repo.
5. **Build and push:** `docker buildx bake --push`, which runs steps 4 and 5 above.
6. **[Verify](#verify).**

Pushing an older version doesn't move `latest`, `<lang>` or `<lang>-<dialect>` back, as long as you build it from that version's own checkout. Those floating tags move with every push, so only push from the newest release.

**Another registry,** for example GHCR (log in with `docker login ghcr.io` first):

```sh
IMAGE=ghcr.io/sudowing/service-engine docker buildx bake --push
```

The second run reuses the build cache, so it mostly uploads.

## <a id="args"></a>Build arguments

| Argument | Dockerfile | Default | |
|---|---|---|---|
| `DIALECT` | both | `all` | `all`, `postgres`, `mysql`, `mssql`, `oracle`, `sqlite` |
| `VERSION` | both | `2.0.0` | the `org.opencontainers.image.version` label (bake passes `VERSION`) |
| `DEBIAN` | both | `bookworm` | the Debian release of the base images |
| `NODE_VERSION` | node | `26` | the `node:<version>-<debian>-slim` base image |
| `RUST_VERSION` | rust | `1.100` | the `rust:<version>-<debian>` build image (the crates need 1.100 or newer) |
| `SERVICE_ENGINE_VERSION` | rust | from `Cargo.lock` | the version of the `service-engine migrate` CLI installed in the image |
| `INSTANT_CLIENT_VERSION` | rust | `23.26.0.0.0` | Oracle Instant Client Basic Lite, for `all` and `oracle` |

To override one for every target with bake, use `--set '*.args.NODE_VERSION=24'`, or use `docker buildx build --build-arg …`.

**Instant Client** is downloaded from Oracle's versioned URL, for example `…/instantclient/2326000/instantclient-basiclite-linux.arm64-23.26.0.0.0.zip`. A new version must be published for both `linux.x64` and `linux.arm64`. Check both before you bump `INSTANT_CLIENT_VERSION`:

```sh
v=23.26.0.0.0; d=$(echo $v | tr -d . | cut -c1-7)
for a in x64 arm64; do
  curl -sIL -o /dev/null -w "%{http_code} $a\n" \
    https://download.oracle.com/otn_software/linux/instantclient/$d/instantclient-basiclite-linux.$a-$v.zip
done
```

`DEBIAN=bookworm` is deliberate. Instant Client 23 links against `libaio.so.1`, which `libaio1` provides on bookworm. Debian trixie renamed the library (`libaio1t64`), so moving to trixie needs a symlink in the Rust runtime stage.

## <a id="troubleshooting"></a>Troubleshooting

| Symptom | Cause and fix |
|---|---|
| `Multi-platform build is not supported for the docker driver` | The default builder can't do multi-arch. Create and `--use` the `docker-container` builder ([setup](#setup)). |
| `exec format error`, or a `linux/arm64` stage fails at once | QEMU isn't registered (often after a reboot). Run `docker run --privileged --rm tonistiigi/binfmt --install amd64,arm64`. |
| `docker exporter does not currently support exporting manifest lists` | `--load` was combined with two platforms. Load one platform at a time ([step 3](#local)), or `--push`. |
| `denied: requested access to the resource is denied` on push | Not logged in to Docker Hub, or the account can't push to `sudowing/service-engine`. Run `docker login`. |
| Rust stage: `linker 'aarch64-linux-gnu-gcc' not found` | The cross toolchain step was skipped. This happens if `TARGETARCH` is unset because the build didn't go through buildx. Build with `docker buildx build` or `bake`. |
| Rust stage: `curl: (22) … 404` while downloading Instant Client | `INSTANT_CLIENT_VERSION` isn't published for that architecture. Check it with the loop [above](#args). |
| Node stage: `sqlite3` runs `node-gyp rebuild` (slow under QEMU) | No prebuilt binary matched. The build still succeeds, just slower. |
| The build is slow the first time | The first Rust build compiles every crate, for both architectures. Later builds reuse BuildKit's cache mounts for the Cargo registry and `target/`. |
