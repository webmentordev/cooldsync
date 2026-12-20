<template>
    <div ref="dropZone" class="relative min-h-screen">
        <div v-if="isOverDropZone && isOwner"
            class="absolute inset-0 z-30 m-2 flex items-center justify-center rounded-2xl border-2 border-dashed border-primary bg-primary-light/90 font-medium text-primary">
            Drop files to upload
        </div>

        <div class="sticky top-0 z-20 flex items-center gap-2 h-14 px-4 bg-white border-b border-gray-200">
            <button v-if="data.folder"
                class="w-9 h-9 rounded-full flex items-center justify-center text-gray-600 hover:bg-gray-100"
                aria-label="Back" @click="up">
                <AppIcon name="back" class="w-5 h-5" />
            </button>
            <h1 class="flex-1 min-w-0 text-lg font-semibold truncate">{{ data.folder ? data.folder.name : 'All files' }}
            </h1>

            <div v-if="isOwner" ref="newRoot" class="relative">
                <button
                    class="flex items-center gap-1 h-9 pl-3 pr-4 rounded-full bg-primary text-sm font-medium text-white hover:bg-primary-hover"
                    @click="newOpen = !newOpen">
                    <AppIcon name="add" class="w-5 h-5" />
                    New
                </button>
                <div v-if="newOpen"
                    class="absolute right-0 mt-2 w-52 py-1 bg-white rounded-xl shadow-lg ring-1 ring-black/5">
                    <button class="w-full flex items-center gap-3 px-4 py-2 text-left hover:bg-gray-100"
                        @click="chooseUpload">
                        <AppIcon name="upload" class="w-5 h-5 text-gray-500" />
                        Upload files
                    </button>
                    <button class="w-full flex items-center gap-3 px-4 py-2 text-left hover:bg-gray-100"
                        @click="newFolder">
                        <AppIcon name="newFolder" class="w-5 h-5 text-gray-500" />
                        New folder
                    </button>
                </div>
            </div>
        </div>

        <p v-if="error" class="mx-4 mt-3 px-3 py-2 rounded-lg bg-red-50 text-sm text-red-700">{{ error }}</p>

        <div v-if="uploads.length" class="border-b border-gray-200 bg-gray-50">
            <div class="flex items-center px-4 py-2 text-sm text-gray-600">
                <span class="flex-1">{{ busy ? 'Uploading' : 'Uploaded' }} {{ doneCount }} of {{ uploads.length
                }}</span>
                <button v-if="!busy" class="text-primary hover:underline" @click="uploads = []">Dismiss</button>
            </div>
            <div v-for="(u, i) in uploads" :key="i" class="px-4 pb-3 flex flex-col gap-1">
                <div class="flex items-center gap-3 text-sm">
                    <span class="flex-1 truncate">{{ u.name }}</span>
                    <span v-if="u.status === 'error'" class="text-red-600">{{ u.message }}</span>
                    <span v-else-if="u.status === 'waiting'" class="text-gray-400">Waiting</span>
                    <span v-else class="text-gray-500">{{ percent(u) }}%</span>
                </div>
                <div class="h-1.5 bg-gray-200 rounded-full overflow-hidden">
                    <div class="h-full transition-all"
                        :class="u.status === 'error' ? 'bg-red-500' : u.status === 'done' ? 'bg-green-500' : 'bg-primary'"
                        :style="{ width: percent(u) + '%' }" />
                </div>
            </div>
        </div>

        <ItemList :folders="data.folders" :files="data.files" :me-id="me?.id"
            :empty-hint="isOwner ? 'Upload files or create a folder to get started' : 'This folder is empty'"
            @open="open" @download="onDownload" @preview="(item) => (previewTarget = item)"
            @share="(kind, item) => (shareTarget = { kind, item })" @rename="rename"
            @move="(kind, item) => (moveTarget = { kind, item })" @remove="remove" />

        <ShareModal v-if="shareTarget" :kind="shareTarget.kind" :item="shareTarget.item" @close="onShareClose" />
        <MoveModal v-if="moveTarget" :kind="moveTarget.kind" :item="moveTarget.item" @close="moveTarget = null"
            @moved="onMoved" />
        <PreviewModal v-if="previewTarget" :item="previewTarget" @close="previewTarget = null" @download="onDownload" />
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

onClickOutside(newRoot, () => (newOpen.value = false))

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