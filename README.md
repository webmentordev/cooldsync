# Cooldsync

Cooldsync is an open-source, self-hosted cloud storage platform delivered as a single executable binary. Store, organize, and share your files on your own servers.

## Features

- Single binary: the web interface is embedded, so deployment is one file
- Nested folders
- Share files and folders with other users
- Super admin account created on first startup, with credentials saved to `auth.txt`
- Admin-only user management
- Super admin can promote users to admin and demote them
- Upload progress indicator
- Optional S3 storage, configured from the admin panel
- SQLite with WAL mode, no external services required
- Activity logging with 90 days cleanup
- HTTP request logs with a traffic graph and top visitors, kept for 10 days
- Block single IP addresses or subnets from the admin panel
- Public API with token authentication for uploading
- CLI to update any user's password or email, promote or demote users, and unblock IPs

## Build & Run

### Option 1: Build from source

Build the project with the included script:

```bash
./build.sh
```

Create a `.env` file in the project root:

```env
JWT_SECRET=your-secret-here
PORT=6577
QUEUE=1
```

Generate a `JWT_SECRET` with:

```bash
openssl rand -hex 32
```

Any long random string (such as a UUID) also works.

Start the server:

```bash
./cooldsync
```

Open `http://localhost:6577` in your browser.

### Option 2: Docker

Build the image:

```bash
docker build -t cooldsync .
```

Run the container:

```bash
docker run -d --name cooldsync \
  -p 6577:6577 \
  -e JWT_SECRET=$(openssl rand -hex 32) \
  -v cooldsync-data:/data \
  cooldsync
```

Keep your `JWT_SECRET` somewhere safe. If it changes between runs, all existing sessions are invalidated.

Open `http://localhost:6577` in your browser.

All persistent data (database, uploaded files, and `auth.txt`) is stored in the `/data` volume.

To read the admin credentials on first launch:

```bash
docker cp cooldsync:/data/auth.txt .
```

### Option 3: Docker Compose

Create a `.env` file next to `compose.yml`:

```env
JWT_SECRET=your-secret-here
```

Then start it:

```bash
docker compose up -d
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

## First Login

On first startup, a super admin account is created and its credentials are written to `auth.txt`:

- Email: `admin@admin.com`
- Username: `admin`
- Password: randomly generated

Sign in with these, then add other users from the Users page. Delete `auth.txt` once you have saved the password somewhere safe.

## Roles

| Role | Description |
|---|---|
| Super admin | The first account. Has admin access and can promote or demote other users. Cannot be demoted or deleted. |
| Admin | Can manage users, for example by adding new ones. Cannot change roles in the web interface. |
| User | A regular account. |

There is only one super admin. When upgrading an existing installation, the oldest account becomes the super admin.

## S3 Storage

By default, files are stored on local disk (in the `/data` volume with Docker). You can also store files in S3.

1. Sign in as an admin and open Settings.
2. Enter your S3 details: endpoint, region, bucket, access key, and secret key.
3. Save the settings.

Once S3 is set up, uploads through the public API can target it with the `s3=true` parameter (see Public API below).

## HTTP Logs & IP Blocking

Admins can open the HTTP logs page to see who is accessing the server.

The page shows:

- A graph of requests and unique IPs for the last 24 hours or 10 days
- The 10 most active IP addresses
- Each request's time, IP, user, status, method, path, duration and user agent
- Filters by IP address and errors only

Entries older than 10 days are deleted automatically. Query strings are not stored. Successful asset, health check, download status and log page requests are not logged.

### Blocking

Enter a single address (`203.0.113.7`) or a subnet (`203.0.113.0/24`). Blocked addresses receive `403 Forbidden` on every request.

- The widest allowed ranges are `/16` for IPv4 and `/48` for IPv6.
- You cannot block your own address.
- Mobile and office networks can share one address, so a block may affect several people.

If you are locked out, remove the block from the command line, using the address or subnet exactly as it was listed, then restart the server:

```bash
./cooldsync unblock-ip 203.0.113.0/24
```

With Docker:

```bash
docker exec cooldsync ./cooldsync unblock-ip 203.0.113.0/24
docker restart cooldsync
```

### Behind a reverse proxy

Set `TRUST_PROXY=1` and make sure your proxy sends the `X-Forwarded-For` header. Without this, every visitor shows the proxy's address. Only enable it when Cooldsync is reachable solely through the proxy, otherwise visitors can fake their IP. Only one proxy hop is supported.

## Managing Users (CLI)

Update any user's password or email, or change their role, from the command line. These commands exit right after running, so the server does not start.

Change a password:

```bash
./cooldsync set-password <email> <new_password>
```

Change an email:

```bash
./cooldsync set-email <old_email> <new_email>
```

Promote a user to admin:

```bash
./cooldsync promote <email>
```

Demote an admin to user:

```bash
./cooldsync demote <email>
```

Examples:

```bash
./cooldsync set-password admin@admin.com MyNewStrongPass123
./cooldsync set-email admin@admin.com me@example.com
./cooldsync promote user@example.com
./cooldsync demote user@example.com
```

Notes:

- Passwords must be at least 8 characters.
- Emails are trimmed and lowercased, and the new email must not already be in use.
- When the `admin@admin.com` password is changed, `auth.txt` is updated with the new password. Changing that account's email updates the `email:` line in `auth.txt`.
- Other users' credentials are never written to `auth.txt`.
- `promote` and `demote` work on any account except the super admin.
- Anyone who can run these commands against `data.db` can change accounts, so limit shell access on the server.
- Run the command from the same directory as `data.db`.
- Passwords passed as arguments can end up in your shell history. Clear it afterwards or prefix the command with a space if your shell supports that.

With Docker:

```bash
docker exec cooldsync ./cooldsync set-password admin@admin.com MyNewStrongPass123
docker exec cooldsync ./cooldsync promote user@example.com
```

## Public API

Upload files from scripts, apps, or forms using an API token.

### Create a token

1. Sign in as an admin and open the API tokens page.
2. Enter a name, for example `Backup script`, and click Create token.
3. Copy the token. It is shown only once.

You can revoke a token from the same page at any time. Anything using it stops working immediately. The page also shows each token's prefix and when it was last used.

### Upload a file

Endpoint:

```
POST /public/upload
```

Send the token in the `Authorization` header as a Bearer token and post the file as multipart form data in the `file` field.

| Parameter | Description |
|---|---|
| `file` | The file to upload (multipart form field) |
| `folder` | The folder the file is uploaded to, for example `Reports/2026` |
| `share_with` | The email address or username of the user the file is shared with |
| `s3` | Set to `true` to store the file in S3. S3 must be set up in Settings |

`folder`, `share_with`, and `s3` are optional and passed as query parameters.

#### curl

```bash
curl -X POST "https://YOUR_DOMAIN.COM/public/upload?folder=Reports/2026&share_with=bob@example.com&s3=true" \
  -H "Authorization: Bearer cs_xxxxxxxx" \
  -F "file=@report.pdf"
```

#### HTML form

```html
<form id="upload">
    <input type="file" name="file" required>
    <button type="submit">Upload</button>
</form>

<script>
document.getElementById('upload').addEventListener('submit', async (e) => {
    e.preventDefault()
    const res = await fetch('https://YOUR_DOMAIN.COM/public/upload?folder=Reports/2026&share_with=bob@example.com&s3=true', {
        method: 'POST',
        headers: { Authorization: 'Bearer cs_xxxxxxxx' },
        body: new FormData(e.target)
    })
    console.log(await res.json())
})
</script>
```

#### Postman

1. Create a `POST` request to `https://YOUR_DOMAIN.COM/public/upload`
2. In Params, add `folder`, `share_with` and, for S3, `s3` with the value `true`
3. In Authorization, choose Bearer Token and paste your token
4. In Body, choose form-data, add a key named `file`, set its type to File and select the file
5. Click Send

## Configuration

| Variable | Default | Description |
|---|---|---|
| `JWT_SECRET` | none, required | Secret used to sign session tokens |
| `PORT` | `6577` | Port to listen on |
| `QUEUE` | `1` | Number of download urls to process at once |
| `TRUST_PROXY` | off | Set to `1` to read the visitor's IP from `X-Forwarded-For`, only behind a reverse proxy |

## Future changes

- ✔️ Public APIs & Usage example
- ✔️ UI improvements
- ✔️ Activity logging with 90 days cleanup
- ✔️ Admin password update using CLI
- ✔️ User's & admin creds update using CLI
- ✔️ User's info, who shared the file
- ✔️ Add files moving in folders
- ✔️ Images & Videos preview in the panel
- ✔️ Show shared file status to the user who shared
- ✔️ Download & keep the file direct from the URL
- ✔️ Url background download with cancel & cleanup
- ✔️ Drag & Drop Uploads
- ✔️ Queue system for background url download
- ✔️ Add Github actions build
- ✔️ Only super admin can promote or demote user to admin
- ✔️ Promote & demote users using CLI
- ✔️ AWS S3 Support - settings in the admin panel
- ✔️ Add IP address & subnet  Blocking
- ✔️ HTTP requests logging in dashboard (10 days retention)
- ✔️ Public share links (7 days or never expiring)
- Signed Url only access
- ❌ Realtime notifications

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