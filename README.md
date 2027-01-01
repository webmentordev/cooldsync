# Cooldsync

Cooldsync is an open-source, self-hosted cloud storage platform delivered as a single executable binary. Store, organize, and share your files on your own servers.

## Features

- Single binary with an embedded web interface
- Nested folders, file moving, and image and video preview
- Drag and drop uploads with progress indicator
- Download files directly from a URL, with a background queue
- Optional image optimization (WebP, smaller size) on upload
- Share files and folders with other users, or with public share links (temporary or never expiring)
- Roles: super admin, admin, and user
- Optional S3 storage, configured from the admin panel
- HTTP request logs and IP or subnet blocking
- Public API with token authentication for uploading
- Activity logging with 90-day cleanup
- SQLite with WAL mode, no external services required
- CLI for password, email, role, and IP unblock management
- Optional auto-ban for IPs that probe for files such as `.env`, `.php`, or WordPress paths
- Link expiry, log retention, image optimization, and download queue managed from the Settings page

## Build & Run

### Option 1: Build from source

```bash
./build.sh
```

Create a `.env` file in the project root:

```env
JWT_SECRET=your-secret-here
PORT=6577
```

Generate a `JWT_SECRET` with `openssl rand -hex 32` (any long random string also works), then start the server:

```bash
./cooldsync
```

Open `http://localhost:6577` in your browser.

### Option 2: Docker

```bash
docker build -t cooldsync .

docker run -d --name cooldsync \
  -p 6577:6577 \
  -e JWT_SECRET=$(openssl rand -hex 32) \
  -v cooldsync-data:/data \
  cooldsync
```

Keep your `JWT_SECRET` somewhere safe. If it changes between runs, all existing sessions are invalidated. All persistent data (database, uploaded files, and `auth.txt`) is stored in the `/data` volume.

### Option 3: Docker Compose

Create a `.env` file next to `compose.yml`:

```env
JWT_SECRET=your-secret-here
```

`compose.yml`:

```yaml
services:
  cooldsync:
    build: .
    ports:
      - "127.0.0.1:6577:6577"
    environment:
      JWT_SECRET: ${JWT_SECRET}
      TRUST_PROXY: ${TRUST_PROXY:-0}
    volumes:
      - cooldsync-data:/data
    restart: unless-stopped

volumes:
  cooldsync-data:
```

```bash
docker compose up -d
```

## First Login

On first startup, a super admin account is created and its credentials are written to `auth.txt`:

- Email: `admin@admin.com`
- Username: `admin`
- Password: randomly generated

With Docker, read it with:

```bash
docker cp cooldsync:/data/auth.txt .
```

Sign in, add other users from the Users page, and delete `auth.txt` once you have saved the password.

## Roles

| Role | Description |
|---|---|
| Super admin | The first account. Manages users and can promote or demote others. Cannot be demoted or deleted. |
| Admin | Manages users, such as adding new ones. Cannot change roles. |
| User | A regular account. |

When upgrading an existing installation, the oldest account becomes the super admin.

## Settings

Admins can change these on the Settings page. Changes apply without a restart.

| Setting | Default | Description |
|---|---|---|
| Auto-ban | off | Block IPs that request suspicious paths |
| HTTP log retention | 10 days | How long request logs are kept (1 to 365) |
| Image scale | 50% | Percent of the original width and height to keep (1 to 100) |
| WebP quality | 50 | Quality of optimized images (1 to 100) |
| Link expiry | 7 days | Lifetime of new temporary share links (1 to 365) |
| Download queue | 1 | Number of URL downloads to run at once (1 to 20) |

## S3 Storage

Files are stored on local disk by default. To use S3, sign in as an admin, open Settings, enter your endpoint, region, bucket, access key, and secret key, then save. API uploads can then use `s3=true`.

## Image Optimization

Tick "Optimize images" in the panel, or pass `optimize=true` in API uploads. JPEG, PNG, WebP, BMP, and TIFF images are converted to WebP and resized using the image scale and WebP quality from Settings.

The original is not kept and metadata is removed. Other files, animated images, images over 50 megapixels, and images that would not get smaller are stored unchanged.

## HTTP Logs & IP Blocking

Admins can view HTTP request logs (kept for 10 days by default) with a traffic graph and top visitors, and block a single IP (`203.0.113.7`) or a subnet (`203.0.113.0/24`). Blocked addresses receive `403 Forbidden`. The widest allowed ranges are `/16` for IPv4 and `/48` for IPv6, and you cannot block your own address.

If you lock yourself out, unblock from the command line and restart the server:

```bash
./cooldsync unblock-ip 203.0.113.0/24
```

With Docker:

```bash
docker exec cooldsync ./cooldsync unblock-ip 203.0.113.0/24
docker restart cooldsync
```

Behind a reverse proxy, set `TRUST_PROXY=1` and make sure your proxy sends `X-Forwarded-For`. Only enable it when Cooldsync is reachable solely through the proxy, otherwise visitors can fake their IP. Only one proxy hop is supported.

### Auto-ban

When enabled in Settings, an IP is blocked as soon as it requests a path part starting with `.env`, `.git`, `.aws`, `wp-`, `wordpress`, or `php`, or ending in `.env` or `.php`.

IPs that have signed in or used a valid API token are never auto-banned, and neither are local or private addresses. Auto-banned IPs show as blocked by `auto` and can be unblocked like any other. Turning auto-ban off keeps existing blocks. Requests from blocked IPs are not logged.

## CLI

These commands exit right after running, so the server does not start. Run them from the same directory as `data.db`.

```bash
./cooldsync set-password <email> <new_password>
./cooldsync set-email <old_email> <new_email>
./cooldsync promote <email>
./cooldsync demote <email>
```

With Docker, prefix each command with `docker exec cooldsync`, for example:

```bash
docker exec cooldsync ./cooldsync set-password admin@admin.com MyNewStrongPass123
```

- Passwords must be at least 8 characters.
- Changing the `admin@admin.com` password or email also updates `auth.txt`. Other users' credentials are never written to it.
- `promote` and `demote` do not work on the super admin.
- Passwords passed as arguments can end up in your shell history.

## Public API

Upload files with an API token. Create one as an admin on the API tokens page (it is shown only once, and can be revoked at any time), then:

```bash
curl -X POST "https://YOUR_DOMAIN.COM/public/upload?folder=Reports/2026&share_with=bob@example.com&s3=true&optimize=true" \
  -H "Authorization: Bearer cs_xxxxxxxx" \
  -F "file=@photo.jpg"
```

| Parameter | Description |
|---|---|
| `file` | The file to upload (multipart form field) |
| `folder` | Optional. Destination folder, for example `Reports/2026` |
| `share_with` | Optional. Email or username of the user to share with |
| `s3` | Optional. Set to `true` to store in S3 |
| `optimize` | Optional. Set to `true` to optimize images |

The API tokens page also includes HTML form and Postman examples.

## Configuration

| Variable | Default | Description |
|---|---|---|
| `JWT_SECRET` | none, required | Secret used to sign session tokens |
| `PORT` | `6577` | Port to listen on |
| `TRUST_PROXY` | off | Set to `1` to read the visitor's IP from `X-Forwarded-For` |
| `MAX_REMOTE_BYTES` | 10 GiB | Largest file that can be downloaded from a URL, in bytes |

## Future changes

- ✔️ Super admin role and GitHub Actions build
- ✔️ S3 support, IP and subnet blocking, HTTP request logs
- ✔️ Public share links (configurable expiry or never expiring)
- ✔️ Optional images optimization when uploaded (WebP, configurable quality and scale)
- ✔️ Auto ban suspicious IP access like .env, .git, .aws, wp-, wordpress or php
- Live files editor for text, html files (for now)
- Let users update their password from the panel
- ❌ (Public share links are available) Signed URL only access
- ❌ (No need) Realtime notifications

```
Just for me to remember
docker build -t ahmertahir/cooldsync:0.1.3 -t ahmertahir/cooldsync:latest .
docker push ahmertahir/cooldsync:0.1.3
docker push ahmertahir/cooldsync:latest

For everyday changes, just commit and push:
$ git add -A
$ git commit -m "fix: describe your change"
$ git push

That builds all targets to check nothing broke, but publishes no release. Leave the version alone.
When you want to release what's on main, bump version in Cargo.toml (say to 0.1.1), then:

$ cargo check
$ git commit -am "chore(release): v0.1.1"
$ git push
$ git tag v0.1.1
$ git push origin v0.1.1
```
## Fake-S3 for testing (Run all commands then test)
```
$ docker rm -f fake-s3
$ docker run -d --name fake-s3 -p 5055:5000 motoserver/moto
$ curl -X PUT http://localhost:5055/cooldsync-test
$ curl -i http://localhost:5055/cooldsync-test

Test Credientials for the panel
Endpoint ----> http://localhost:5055
Region ----> us-east-1
Bucket ---->  cooldsync-test
Access key ----> test
Secret key ----> test
```