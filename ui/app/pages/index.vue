<template>
    <div ref="dropZone" class="relative min-h-screen bg-bg">
        <div v-if="isOverDropZone && isOwner"
            class="absolute inset-0 z-30 m-2 flex items-center justify-center rounded-xl border border-dashed border-primary bg-primary-light/90 font-medium text-primary">
            Drop files to upload
        </div>

        <div class="bar">
            <button v-if="data.folder" class="icon-btn" aria-label="Back" @click="up">
                <AppIcon name="back" class="w-4 h-4" />
            </button>
            <h1 class="flex-1 min-w-0 font-medium truncate">{{ data.folder ? data.folder.name : 'All files' }}</h1>
            <label v-if="isOwner" class="flex items-center gap-2 text-sm text-muted cursor-pointer select-none">
                <input v-model="optimize" type="checkbox" class="accent-primary" />
                Optimize images
            </label>
            <label v-if="isOwner && s3Ready"
                class="flex items-center gap-2 text-sm text-muted cursor-pointer select-none">
                <input v-model="toS3" type="checkbox" class="accent-primary" />
                Upload to S3
            </label>
            <div v-if="isOwner" ref="newRoot" class="relative">
                <button class="btn btn-primary" @click="newOpen = !newOpen">
                    <AppIcon name="add" class="w-4 h-4" />
                    New
                </button>
                <div v-if="newOpen" class="menu">
                    <button class="menu-item" @click="chooseUpload">
                        <AppIcon name="upload" class="w-4 h-4 text-muted" />
                        Upload files
                    </button>
                    <button class="menu-item" @click="fetchLink">
                        <AppIcon name="link" class="w-4 h-4 text-muted" />
                        From link
                    </button>
                    <button class="menu-item" @click="newFolder">
                        <AppIcon name="newFolder" class="w-4 h-4 text-muted" />
                        New folder
                    </button>
                </div>
            </div>
        </div>

        <p v-if="error" class="alert mx-4 mt-3">{{ error }}</p>

        <div v-if="uploads.length" class="card m-4">
            <div class="flex items-center px-4 py-2 text-sm text-muted">
                <span class="flex-1">{{ busy ? 'Uploading' : 'Uploaded' }} {{ doneCount }} of {{ uploads.length
                }}</span>
                <button v-if="!busy" class="text-primary hover:underline" @click="uploads = []">Dismiss</button>
            </div>
            <div v-for="(u, i) in uploads" :key="i" class="px-4 pb-3 flex flex-col gap-1.5">
                <div class="flex items-center gap-3 text-sm">
                    <span class="flex-1 truncate">{{ u.name }}</span>
                    <span v-if="u.status === 'error'" class="text-red-400">{{ u.message }}</span>
                    <span v-else-if="u.status === 'waiting'" class="text-muted">Waiting</span>
                    <span v-else-if="u.s3 && u.status === 'uploading' && u.loaded >= u.size" class="text-muted">Saving
                        to S3</span>
                    <span v-else class="font-mono text-xs text-muted">{{ percent(u) }}%</span>
                </div>
                <div class="h-1 bg-line rounded-full overflow-hidden">
                    <div class="h-full transition-all" :class="u.status === 'error' ? 'bg-red-500' : 'bg-primary'"
                        :style="{ width: percent(u) + '%' }" />
                </div>
            </div>
        </div>

        <div v-if="downloads.length" class="card m-4">
            <div class="px-4 py-2 text-sm text-muted">Downloads from links</div>
            <div v-for="j in downloads" :key="j.id" class="px-4 pb-3 flex flex-col gap-1.5">
                <div class="flex items-center gap-3 text-sm">
                    <div class="flex-1 min-w-0">
                        <div class="truncate">{{ j.name }}</div>
                        <div class="truncate text-xs text-muted">
                            {{ j.source }}
                            <span v-if="j.owner_id !== me?.id">Added by {{ j.owner_name }}</span>
                        </div>
                    </div>
                    <span v-if="j.status === 'failed'" class="text-red-400">{{ j.error }}</span>
                    <span v-else-if="j.status === 'cancelled'" class="text-muted">Cancelled</span>
                    <span v-else-if="j.status === 'done'" class="text-primary">Saved</span>
                    <span v-else class="text-muted">{{ downloadLabel(j) }}</span>
                    <button v-if="j.status === 'queued' || j.status === 'downloading'"
                        class="text-primary hover:underline" @click="cancelDownload(j)">Cancel</button>
                    <button v-else class="text-primary hover:underline" @click="dismissDownload(j)">Dismiss</button>
                </div>
                <div v-if="j.status === 'downloading' || j.status === 'done'"
                    class="h-1 bg-line rounded-full overflow-hidden">
                    <div class="h-full bg-primary transition-all"
                        :class="j.status === 'downloading' && !j.total ? 'animate-pulse' : ''"
                        :style="{ width: downloadPercent(j) + '%' }" />
                </div>
            </div>
        </div>

        <ItemList :folders="data.folders" :files="data.files" :me-id="me?.id"
            @link="(kind, item) => (linkTarget = item)"
            :empty-hint="isOwner ? 'Upload files or create a folder to get started' : 'This folder is empty'"
            @open="open" @download="onDownload" @preview="(item) => (previewTarget = item)"
            @share="(kind, item) => (shareTarget = { kind, item })" @rename="rename"
            @move="(kind, item) => (moveTarget = { kind, item })" @remove="remove" />

        <ShareModal v-if="shareTarget" :kind="shareTarget.kind" :item="shareTarget.item" @close="onShareClose" />
        <MoveModal v-if="moveTarget" :kind="moveTarget.kind" :item="moveTarget.item" @close="moveTarget = null"
            @moved="onMoved" />
        <PreviewModal v-if="previewTarget" :item="previewTarget"
            @link="(item) => { previewTarget = null; linkTarget = item }" @close="previewTarget = null"
            @download="onDownload" />
        <LinkModal v-if="linkTarget" :item="linkTarget" @close="linkTarget = null" />
    </div>
</template>

<script setup>
definePageMeta({ middleware: 'auth' })

const api = useApi()
const route = useRoute()
const download = useDownload()
const sendFile = useUpload()
const { me } = useMe()

const data = ref({ folder: null, folders: [], files: [] })
const error = ref('')
const uploads = ref([])
const shareTarget = ref(null)
const moveTarget = ref(null)
const previewTarget = ref(null)
const dropZone = ref(null)
const newRoot = ref(null)
const newOpen = ref(false)
const downloads = ref([])
let activeIds = new Set()
const toS3 = ref(false)
const optimize = ref(false)
const s3Ready = ref(false)
const linkTarget = ref(null)

onClickOutside(newRoot, () => (newOpen.value = false))

const folderId = computed(() => route.query.folder || undefined)
const isOwner = computed(() => !data.value.folder || data.value.folder.owner_id === me.value?.id)
const busy = computed(() => uploads.value.some((u) => u.status === 'waiting' || u.status === 'uploading'))
const doneCount = computed(() => uploads.value.filter((u) => u.status === 'done').length)


onMounted(async () => {
    try {
        s3Ready.value = (await api('/api/settings/s3/status')).configured
    } catch {
        s3Ready.value = false
    }
})

async function load() {
    try {
        data.value = await api('/api/browse', { query: { folder_id: folderId.value } })
    } catch (e) {
        error.value = e?.data?.error || 'Failed to load'
    }
}

watch(folderId, load, { immediate: true })

async function run(fn) {
    error.value = ''
    try {
        await fn()
        await load()
    } catch (e) {
        error.value = e?.data?.error || 'Something went wrong'
    }
}

function onShareClose() {
    shareTarget.value = null
    load()
}

function percent(u) {
    if (u.status === 'waiting') return 0
    if (u.status === 'done' || u.size === 0) return 100
    return Math.floor((u.loaded / u.size) * 100)
}

function onMoved() {
    moveTarget.value = null
    load()
}

async function upload(files) {
    if (!files.length || busy.value || !isOwner.value) return

    error.value = ''
    const targetFolder = folderId.value
    const useS3 = toS3.value
    const useOptimize = optimize.value
    uploads.value = files.map((f) => ({
        name: f.name,
        size: f.size,
        loaded: 0,
        status: 'waiting',
        message: '',
        s3: useS3,
    }))

    for (let i = 0; i < files.length; i++) {
        const item = uploads.value[i]
        item.status = 'uploading'
        try {
            await sendFile(files[i], targetFolder, (loaded) => (item.loaded = loaded), useS3, useOptimize)
            item.loaded = item.size
            item.status = 'done'
        } catch (err) {
            item.status = 'error'
            item.message = err.message
        }
    }

    if (folderId.value === targetFolder) await load()

    if (uploads.value.every((u) => u.status === 'done')) {
        setTimeout(() => {
            if (!busy.value) uploads.value = []
        }, 1500)
    }
}

async function fetchLink() {
    newOpen.value = false
    if (!isOwner.value) return
    const link = prompt('Link to the file')?.trim()
    if (!link) return

    error.value = ''
    try {
        await api('/api/downloads', {
            method: 'POST',
            body: { url: link, folder_id: folderId.value ?? null, s3: toS3.value, optimize: optimize.value },
        })
        await refreshDownloads()
    } catch (e) {
        error.value = e?.data?.error || 'Could not start the download'
    }
}

async function refreshDownloads() {
    try {
        const list = await api('/api/downloads')
        const justDone = list.filter((j) => j.status === 'done' && activeIds.has(j.id))
        activeIds = new Set(list.filter((j) => j.status === 'queued' || j.status === 'downloading').map((j) => j.id))
        downloads.value = list
        if (justDone.length) {
            load()
            justDone.forEach((j) => setTimeout(() => dismissDownload(j), 4000))
        }
    } catch {
        // keep the last known list
    }
}

async function cancelDownload(j) {
    error.value = ''
    try {
        await api(`/api/downloads/${j.id}/cancel`, { method: 'POST' })
    } catch (e) {
        if ((e?.status ?? e?.statusCode) !== 409) error.value = e?.data?.error || 'Could not cancel'
    }
    await refreshDownloads()
}

async function dismissDownload(j) {
    try {
        await api(`/api/downloads/${j.id}`, { method: 'DELETE' })
    } catch {
        // already dismissed
    }
    await refreshDownloads()
}

function downloadPercent(j) {
    if (j.status === 'done') return 100
    if (!j.total) return 100
    return Math.min(100, Math.floor((j.downloaded / j.total) * 100))
}

function formatBytes(n) {
    if (n < 1024) return `${n} B`
    const units = ['KB', 'MB', 'GB', 'TB']
    let v = n / 1024
    let i = 0
    while (v >= 1024 && i < units.length - 1) {
        v /= 1024
        i++
    }
    return `${v.toFixed(v < 10 ? 1 : 0)} ${units[i]}`
}

function downloadLabel(j) {
    if (j.status === 'queued') return j.queue_position ? `Queued #${j.queue_position}` : 'Queued'
    return j.total
        ? `${formatBytes(j.downloaded)} of ${formatBytes(j.total)}`
        : formatBytes(j.downloaded)
}

const pollMs = computed(() =>
    downloads.value.some((j) => j.status === 'queued' || j.status === 'downloading') ? 1500 : 8000,
)
useIntervalFn(refreshDownloads, pollMs, { immediate: true, immediateCallback: true })

const { open: openDialog, onChange } = useFileDialog({ multiple: true, reset: true })
onChange((list) => upload(Array.from(list ?? [])))

const { isOverDropZone } = useDropZone(dropZone, {
    dataTypes: (types) => types.includes('Files'),
    multiple: true,
    preventDefaultForUnhandled: true,
    onDrop: (files) => upload(files ?? []),
})

function chooseUpload() {
    newOpen.value = false
    openDialog()
}

function open(id) {
    navigateTo({ path: '/', query: { folder: id } })
}

function up() {
    const f = data.value.folder
    if (f.parent_id) return navigateTo({ path: '/', query: { folder: f.parent_id } })
    return navigateTo(f.owner_id === me.value?.id ? '/' : '/shared')
}

function newFolder() {
    newOpen.value = false
    const name = prompt('Folder name')
    if (!name) return
    run(() =>
        api('/api/folders', { method: 'POST', body: { name, parent_id: folderId.value ?? null } }),
    )
}

async function onDownload(file) {
    error.value = ''
    try {
        await download(file)
    } catch {
        error.value = 'Download failed'
    }
}

function rename(kind, item) {
    const name = prompt('New name', item.name)
    if (!name || name === item.name) return
    run(() => api(`/api/${kind}s/${item.id}`, { method: 'PATCH', body: { name } }))
}

function remove(kind, item) {
    const extra = kind === 'folder' ? ' and everything inside it' : ''
    if (!confirm(`Delete "${item.name}"${extra}?`)) return
    run(() => api(`/api/${kind}s/${item.id}`, { method: 'DELETE' }))
}
</script>