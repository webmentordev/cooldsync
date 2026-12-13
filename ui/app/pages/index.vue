<template>
    <div ref="dropZone" class="relative flex flex-col gap-4">
        <div v-if="isOverDropZone && isOwner"
            class="absolute inset-0 z-10 flex items-center justify-center rounded-xl border-2 border-dashed border-indigo-500 bg-indigo-50/90 text-indigo-700 font-medium">
            Drop files to upload
        </div>

        <div class="flex items-center gap-3">
            <button v-if="data.folder" class="text-gray-600 hover:text-indigo-600" @click="up">← Back</button>
            <h1 class="flex-1 text-xl font-semibold truncate">{{ data.folder ? data.folder.name : 'My files' }}</h1>

            <template v-if="isOwner">
                <button class="px-3 py-2 text-sm bg-white rounded-lg shadow hover:bg-gray-50" @click="newFolder">
                    New folder
                </button>
                <button
                    class="px-3 py-2 text-sm text-white bg-indigo-600 rounded-lg hover:bg-indigo-700 disabled:opacity-60"
                    :disabled="busy" @click="openDialog()">
                    Upload
                </button>
            </template>
        </div>

        <p v-if="error" class="text-sm text-red-600">{{ error }}</p>

        <div v-if="uploads.length" class="bg-white rounded-xl shadow divide-y divide-gray-100">
            <div class="px-4 py-2 flex items-center text-sm text-gray-500">
                <span class="flex-1">{{ doneCount }} of {{ uploads.length }} uploaded</span>
                <button v-if="!busy" class="hover:text-gray-900" @click="uploads = []">Dismiss</button>
            </div>
            <div v-for="(u, i) in uploads" :key="i" class="px-4 py-3 flex flex-col gap-2">
                <div class="flex items-center gap-3 text-sm">
                    <span class="flex-1 truncate">{{ u.name }}</span>
                    <span v-if="u.status === 'error'" class="text-red-600">{{ u.message }}</span>
                    <span v-else-if="u.status === 'waiting'" class="text-gray-400">Waiting</span>
                    <span v-else class="text-gray-500">{{ percent(u) }}%</span>
                </div>
                <div class="h-2 bg-gray-100 rounded-full overflow-hidden">
                    <div class="h-full transition-all"
                        :class="u.status === 'error' ? 'bg-red-500' : u.status === 'done' ? 'bg-green-500' : 'bg-indigo-600'"
                        :style="{ width: percent(u) + '%' }" />
                </div>
            </div>
        </div>

        <ItemList :folders="data.folders" :files="data.files" :me-id="me?.id" @open="open" @download="onDownload"
            @share="(kind, item) => (shareTarget = { kind, item })" @rename="rename" @remove="remove" />

        <ShareModal v-if="shareTarget" :kind="shareTarget.kind" :item="shareTarget.item" @close="shareTarget = null" />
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
const dropZone = ref(null)

const folderId = computed(() => route.query.folder || undefined)
const isOwner = computed(() => !data.value.folder || data.value.folder.owner_id === me.value?.id)
const busy = computed(() => uploads.value.some((u) => u.status === 'waiting' || u.status === 'uploading'))
const doneCount = computed(() => uploads.value.filter((u) => u.status === 'done').length)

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

function percent(u) {
    if (u.status === 'waiting') return 0
    if (u.status === 'done' || u.size === 0) return 100
    return Math.floor((u.loaded / u.size) * 100)
}

async function upload(files) {
    if (!files.length || busy.value || !isOwner.value) return

    error.value = ''
    const targetFolder = folderId.value
    uploads.value = files.map((f) => ({
        name: f.name,
        size: f.size,
        loaded: 0,
        status: 'waiting',
        message: '',
    }))

    for (let i = 0; i < files.length; i++) {
        const item = uploads.value[i]
        item.status = 'uploading'
        try {
            await sendFile(files[i], targetFolder, (loaded) => (item.loaded = loaded))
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

const { open: openDialog, onChange } = useFileDialog({ multiple: true, reset: true })
onChange((list) => upload(Array.from(list ?? [])))

const { isOverDropZone } = useDropZone(dropZone, {
    onDrop: (files) => upload(files ?? []),
})

function open(id) {
    navigateTo({ path: '/', query: { folder: id } })
}

function up() {
    const f = data.value.folder
    if (f.parent_id) return navigateTo({ path: '/', query: { folder: f.parent_id } })
    return navigateTo(f.owner_id === me.value?.id ? '/' : '/shared')
}

function newFolder() {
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