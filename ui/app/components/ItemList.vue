<template>
    <div ref="root">
        <div v-if="!rows.length" class="flex flex-col items-center gap-2 px-4 py-24 text-center">
            <AppIcon name="folder" class="w-12 h-12 text-muted" />
            <p class="font-medium">{{ emptyTitle }}</p>
            <p class="text-sm text-muted">{{ emptyHint }}</p>
        </div>

        <template v-else>
            <div
                class="flex items-center h-9 px-4 font-mono text-xs uppercase text-muted border-b border-line bg-surface">
                <span class="flex-1">Name</span>
                <span class="w-28 hidden sm:block text-right">Size</span>
                <span class="w-36 hidden md:block text-right">Modified</span>
                <span class="w-12" />
            </div>

            <div v-for="r in rows" :key="r.key"
                class="flex items-center h-14 px-4 border-b border-line hover:bg-surface">
                <button class="flex-1 min-w-0 flex items-center gap-3 text-left text-sm"
                    :class="r.kind === 'file' && !canPreview(r.item) ? 'cursor-default' : ''" @click="onRowClick(r)">
                    <AppIcon :name="r.kind" class="w-7 h-7 shrink-0"
                        :class="r.kind === 'folder' ? 'text-primary' : 'text-muted'" />
                    <span class="min-w-0">
                        <span class="flex items-center gap-2">
                            <span class="truncate" :class="r.kind === 'folder' ? 'font-medium' : ''">{{ r.item.name
                            }}</span>
                            <span v-if="r.item.storage === 's3'"
                                class="shrink-0 px-1.5 rounded-full border border-line bg-raised font-mono text-xs text-muted">S3</span>
                        </span>
                        <span v-if="showOwner && r.item.owner_username" class="block truncate text-xs text-muted"
                            :title="r.item.owner_email">
                            Shared by {{ r.item.owner_username }} · {{ r.item.owner_email }}
                        </span>
                        <span v-else-if="r.item.shared_count > 0" class="flex items-center gap-1 text-xs text-muted"
                            :title="`Shared with ${r.item.shared_with}`">
                            <AppIcon name="people" class="w-3.5 h-3.5 shrink-0" />
                            <span class="truncate">Shared with {{ r.item.shared_with }}</span>
                        </span>
                    </span>
                </button>

                <span class="w-28 hidden sm:block font-mono text-xs text-muted text-right">{{ sizeLabel(r) }}</span>
                <span class="w-36 hidden md:block text-xs text-muted text-right">{{ ago(r.item.updated_at) }}</span>

                <div class="relative w-12 flex justify-end">
                    <button v-if="hasMenu(r)" class="icon-btn" aria-label="Actions"
                        @click="openKey = openKey === r.key ? null : r.key">
                        <AppIcon name="more" class="w-4 h-4" />
                    </button>

                    <div v-if="openKey === r.key" class="menu top-full">
                        <button v-if="r.kind === 'file'" class="menu-item" @click="pick('download', r)">
                            <AppIcon name="download" class="w-4 h-4 text-muted" />
                            Download
                        </button>
                        <template v-if="r.item.owner_id === meId">
                            <button v-if="r.kind === 'file'" class="menu-item" @click="pick('link', r)">
                                <AppIcon name="link" class="w-4 h-4 text-muted" />
                                Get link
                            </button>
                            <button class="menu-item" @click="pick('share', r)">
                                <AppIcon name="share" class="w-4 h-4 text-muted" />
                                Share
                            </button>
                            <button class="menu-item" @click="pick('rename', r)">
                                <AppIcon name="edit" class="w-4 h-4 text-muted" />
                                Rename
                            </button>
                            <button class="menu-item" @click="pick('move', r)">
                                <AppIcon name="move" class="w-4 h-4 text-muted" />
                                Move
                            </button>
                            <button class="menu-item text-red-400" @click="pick('remove', r)">
                                <AppIcon name="delete" class="w-4 h-4" />
                                Delete
                            </button>
                        </template>
                    </div>
                </div>
            </div>
        </template>
    </div>
</template>

<script setup>
const props = defineProps({
    folders: { type: Array, default: () => [] },
    files: { type: Array, default: () => [] },
    meId: { type: String, default: '' },
    showOwner: { type: Boolean, default: false },
    emptyTitle: { type: String, default: 'No files in here' },
    emptyHint: { type: String, default: 'Upload files or create a folder to get started' },
})

const emit = defineEmits(['open', 'download', 'preview', 'share', 'rename', 'move', 'remove', 'link'])

const root = ref(null)
const openKey = ref(null)
onClickOutside(root, () => (openKey.value = null))

const rows = computed(() => [
    ...props.folders.map((item) => ({ kind: 'folder', item, key: `folder:${item.id}` })),
    ...props.files.map((item) => ({ kind: 'file', item, key: `file:${item.id}` })),
])

function hasMenu(r) {
    return r.kind === 'file' || r.item.owner_id === props.meId
}

function canPreview(item) {
    return /^(image|video)\//.test(item.mime || '')
}

function onRowClick(r) {
    if (r.kind === 'folder') emit('open', r.item.id)
    else if (canPreview(r.item)) emit('preview', r.item)
}

function pick(action, r) {
    openKey.value = null
    if (action === 'download') emit('download', r.item)
    else emit(action, r.kind, r.item)
}

function sizeLabel(r) {
    if (r.kind === 'folder') {
        const n = r.item.item_count
        return `${n} ${n === 1 ? 'item' : 'items'}`
    }
    let bytes = r.item.size
    if (bytes < 1024) return `${bytes} B`
    const units = ['KB', 'MB', 'GB', 'TB']
    let i = -1
    do {
        bytes /= 1024
        i++
    } while (bytes >= 1024 && i < units.length - 1)
    return `${bytes.toFixed(1)} ${units[i]}`
}

const rtf = new Intl.RelativeTimeFormat(undefined, { numeric: 'auto' })
const units = [
    ['year', 31536000],
    ['month', 2592000],
    ['day', 86400],
    ['hour', 3600],
    ['minute', 60],
]

function ago(value) {
    const seconds = (new Date(value.replace(' ', 'T') + 'Z').getTime() - Date.now()) / 1000
    for (const [unit, size] of units) {
        if (Math.abs(seconds) >= size) return rtf.format(Math.round(seconds / size), unit)
    }
    return 'just now'
}
</script>