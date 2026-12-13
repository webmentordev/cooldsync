# Cooldsync

Cooldsync is an open-source, self-hosted cloud storage platform delivered as a single executable binary. Store, organize, and share your files on your own servers.

## Features

- Single binary: the web interface is embedded, so deployment is one file
- Nested folders
- Share files and folders with other users
- Admin account created on first startup, with credentials saved to `auth.txt`
- Admin-only user management
- Upload progress indicator
- SQLite with WAL mode, no external services required

## Build & Run

Build the project with the included script:

```bash
./build.sh
```

Create a `.env` file in the project root:

```env
JWT_SECRET=your-secret-here
PORT=6577
DOMAIN=http://127.0.0.1:6577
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

## First Login

On first startup, an admin account is created and its credentials are written to `auth.txt`:

- Email: `admin@admin.com`
- Username: `admin`
- Password: randomly generated

Sign in with these, then add other users from the Users page. Delete `auth.txt` once you have saved the password somewhere safe.

## Configuration

| Variable | Default | Description |
|---|---|---|
| `JWT_SECRET` | none, required | Secret used to sign session tokens |
| `PORT` | `6577` | Port to listen on |
| `DOMAIN` | `http://127.0.0.1:<PORT>` | Public URL of the instance |


## Future changes
```
- Public APIs
- UI improvements
- Realtime notifications
- Logging activity
```