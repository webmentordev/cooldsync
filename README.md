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

### Option 1: Build from source

Build the project with the included script:

```bash
./build.sh
```

Create a `.env` file in the project root:

```env
JWT_SECRET=your-secret-here
PORT=6577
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
      - "6577:6577"
    environment:
      JWT_SECRET: ${JWT_SECRET}
    volumes:
      - cooldsync-data:/data
    restart: unless-stopped

volumes:
  cooldsync-data:
```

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

## Future changes

- ✔️ Public APIs & Usage example
- ✔️ UI improvements
- ✔️ Activity logging with 90 days cleanup
- Realtime notifications
- User's info, who shared the file
- User's & admin creds update
- Admin password update using CLI
- Download & keep the file direct from the URL