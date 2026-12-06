# The service-engine image matrix: every language x dialect, multi-arch.
#
#   docker buildx bake                      # everything (12 images x 2 arches)
#   docker buildx bake node rust            # the two superset images
#   docker buildx bake rust-postgres        # one image
#   docker buildx bake --push               # build and push
#   docker buildx bake --print              # show the plan and every tag
#
# See DOCKER_BUILDING.md.

variable "IMAGE" {
  default = "sudowing/service-engine"
}

# the release being built: tags get 2.0.0, 2.0 and 2 forms
variable "VERSION" {
  default = "2.0.0"
}

# which language's superset image `latest`, `2.0.0`, `2.0` and `2` point to
variable "LATEST_LANG" {
  default = "node"
}

variable "PLATFORMS" {
  default = "linux/amd64,linux/arm64"
}

# "2.0.0" -> "2.0"
function "minor" {
  params = [v]
  result = join(".", slice(split(".", v), 0, 2))
}

# "2.0.0" -> "2"
function "major" {
  params = [v]
  result = split(".", v)[0]
}

# the tag suffix: `rust` for a superset image, `rust-postgres` for one dialect
function "suffix" {
  params = [lang, dialect]
  result = dialect == "all" ? lang : "${lang}-${dialect}"
}

function "tags" {
  params = [lang, dialect]
  result = concat(
    [
      "${IMAGE}:${suffix(lang, dialect)}",
      "${IMAGE}:${VERSION}-${suffix(lang, dialect)}",
      "${IMAGE}:${minor(VERSION)}-${suffix(lang, dialect)}",
      "${IMAGE}:${major(VERSION)}-${suffix(lang, dialect)}",
    ],
    # Redshift speaks the Postgres protocol: the postgres image serves it, and
    # is also tagged `<lang>-redshift` so users find it by name
    dialect == "postgres" ? [
      "${IMAGE}:${lang}-redshift",
      "${IMAGE}:${VERSION}-${lang}-redshift",
      "${IMAGE}:${minor(VERSION)}-${lang}-redshift",
      "${IMAGE}:${major(VERSION)}-${lang}-redshift",
    ] : [],
    lang == LATEST_LANG && dialect == "all" ? [
      "${IMAGE}:latest",
      "${IMAGE}:${VERSION}",
      "${IMAGE}:${minor(VERSION)}",
      "${IMAGE}:${major(VERSION)}",
    ] : []
  )
}

group "default" {
  targets = ["node-all", "rust-all", "node-dialects", "rust-dialects"]
}

# the superset images
group "node" {
  targets = ["node-all"]
}

group "rust" {
  targets = ["rust-all"]
}

group "superset" {
  targets = ["node-all", "rust-all"]
}

# the single-dialect images
group "node-dialects" {
  targets = ["node-postgres", "node-mysql", "node-mssql", "node-oracle", "node-sqlite"]
}

group "rust-dialects" {
  targets = ["rust-postgres", "rust-mysql", "rust-mssql", "rust-oracle", "rust-sqlite"]
}

target "image" {
  name = "${lang}-${dialect}"
  matrix = {
    lang    = ["node", "rust"]
    dialect = ["all", "postgres", "mysql", "mssql", "oracle", "sqlite"]
  }
  context   = lang
  platforms = split(",", PLATFORMS)
  args = {
    DIALECT = dialect
    VERSION = VERSION
  }
  tags = tags(lang, dialect)
}
