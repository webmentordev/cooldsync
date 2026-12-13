<template>
    <div class="bg-white rounded-xl shadow divide-y divide-gray-100">
        <p v-if="!folders.length && !files.length" class="p-8 text-center text-gray-500">Nothing here</p>

        <div v-for="f in folders" :key="f.id" class="flex items-center gap-3 px-4 py-3">
            <button class="flex-1 text-left font-medium hover:text-indigo-600" @click="$emit('open', f.id)">
                📁 {{ f.name }}
                <span class="ml-2 text-xs font-normal text-gray-400">
                    {{ f.item_count }} {{ f.item_count === 1 ? 'item' : 'items' }}
                </span>
            </button>
            <template v-if="f.owner_id === meId">
                <button class="text-sm text-gray-500 hover:text-indigo-600"
                    @click="$emit('share', 'folder', f)">Share</button>
                <button class="text-sm text-gray-500 hover:text-indigo-600"
                    @click="$emit('rename', 'folder', f)">Rename</button>
                <button class="text-sm text-gray-500 hover:text-red-600"
                    @click="$emit('remove', 'folder', f)">Delete</button>
            </template>
        </div>

        <div v-for="f in files" :key="f.id" class="flex items-center gap-3 px-4 py-3">
            <button class="flex-1 text-left hover:text-indigo-600" @click="$emit('download', f)">
                📄 {{ f.name }}
                <span class="ml-2 text-xs text-gray-400">{{ formatSize(f.size) }}</span>
            </button>
            <template v-if="f.owner_id === meId">
                <button class="text-sm text-gray-500 hover:text-indigo-600"
                    @click="$emit('share', 'file', f)">Share</button>
                <button class="text-sm text-gray-500 hover:text-indigo-600"
                    @click="$emit('rename', 'file', f)">Rename</button>
                <button class="text-sm text-gray-500 hover:text-red-600"
                    @click="$emit('remove', 'file', f)">Delete</button>
            </template>
        </div>
    </div>
</template>

<script setup>
defineProps({
    folders: { type: Array, default: () => [] },
    files: { type: Array, default: () => [] },
    meId: { type: String, default: '' },
})

defineEmits(['open', 'download', 'share', 'rename', 'remove'])

function formatSize(bytes) {
    if (bytes < 1024) return `${bytes} B`
    const units = ['KB', 'MB', 'GB', 'TB']
    let i = -1
    do {
        bytes /= 1024
        i++
    } while (bytes >= 1024 && i < units.length - 1)
    return `${bytes.toFixed(1)} ${units[i]}`
}
</script>