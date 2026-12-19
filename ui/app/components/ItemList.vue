<template>
    <div ref="root">
        <div v-if="!rows.length" class="flex flex-col items-center gap-2 px-4 py-24 text-center">
            <AppIcon name="folder" class="w-16 h-16 text-gray-300" />
            <p class="text-lg font-medium text-gray-700">{{ emptyTitle }}</p>
            <p class="text-sm text-gray-500">{{ emptyHint }}</p>
        </div>

        <template v-else>
            <div class="flex items-center h-10 px-4 text-sm text-gray-500 border-b border-gray-200">
                <span class="flex-1">Name</span>
                <span class="w-28 hidden sm:block text-right">Size</span>
                <span class="w-36 hidden md:block text-right">Modified</span>
                <span class="w-12" />
            </div>

            <div v-for="r in rows" :key="r.key"
                class="flex items-center h-14 px-4 border-b border-gray-100 hover:bg-gray-50">
                <button class="flex-1 min-w-0 flex items-center gap-3 text-left"
                    :class="r.kind === 'file' && !canPreview(r.item) ? 'cursor-default' : ''" @click="onRowClick(r)">
                    <AppIcon :name="r.kind" class="w-9 h-9 shrink-0"
                        :class="r.kind === 'folder' ? 'text-primary' : 'text-gray-400'" />
                    <span class="min-w-0">
                        <span class="block truncate" :class="r.kind === 'folder' ? 'font-medium' : ''">{{ r.item.name
                            }}</span>
                        <span v-if="showOwner && r.item.owner_username" class="block truncate text-xs text-gray-500"
                            :title="r.item.owner_email">
                            Shared by {{ r.item.owner_username }} · {{ r.item.owner_email }}
                        </span>
                        <span v-else-if="r.item.shared_count > 0" class="flex items-center gap-1 text-xs text-gray-500"
                            :title="`Shared with ${r.item.shared_with}`">
                            <AppIcon name="people" class="w-3.5 h-3.5 shrink-0" />
                            <span class="truncate">Shared with {{ r.item.shared_with }}</span>
                        </span>
                    </span>
                </button>

                <span class="w-28 hidden sm:block text-sm text-gray-500 text-right">{{ sizeLabel(r) }}</span>
                <span class="w-36 hidden md:block text-sm text-gray-500 text-right">{{ ago(r.item.updated_at) }}</span>

                <div class="relative w-12 flex justify-end">
                    <button v-if="hasMenu(r)"
                        class="w-9 h-9 rounded-full flex items-center justify-center text-gray-600 hover:bg-gray-200"
                        aria-label="Actions" @click="openKey = openKey === r.key ? null : r.key">
                        <AppIcon name="more" class="w-5 h-5" />
                    </button>

                    <div v-if="openKey === r.key"
                        class="absolute right-0 top-full z-10 mt-1 w-48 py-1 bg-white rounded-xl shadow-lg ring-1 ring-black/5">
                        <button v-if="r.kind === 'file'"
                            class="w-full flex items-center gap-3 px-4 py-2 text-left hover:bg-gray-100"
                            @click="pick('download', r)">
                            <AppIcon name="download" class="w-5 h-5 text-gray-500" />
                            Download
                        </button>
                        <template v-if="r.item.owner_id === meId">
                            <button class="w-full flex items-center gap-3 px-4 py-2 text-left hover:bg-gray-100"
                                @click="pick('share', r)">
                                <AppIcon name="share" class="w-5 h-5 text-gray-500" />
                                Share
                            </button>
                            <button class="w-full flex items-center gap-3 px-4 py-2 text-left hover:bg-gray-100"
                                @click="pick('rename', r)">
                                <AppIcon name="edit" class="w-5 h-5 text-gray-500" />
                                Rename
                            </button>
                            <button class="w-full flex items-center gap-3 px-4 py-2 text-left hover:bg-gray-100"
                                @click="pick('move', r)">
                                <AppIcon name="move" class="w-5 h-5 text-gray-500" />
                                Move
                            </button>
                            <button
                                class="w-full flex items-center gap-3 px-4 py-2 text-left text-red-600 hover:bg-red-50"
                                @click="pick('remove', r)">
                                <AppIcon name="delete" class="w-5 h-5" />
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

const emit = defineEmits(['open', 'download', 'preview', 'share', 'rename', 'move', 'remove'])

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