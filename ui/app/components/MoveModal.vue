<template>
    <div class="fixed inset-0 z-10 bg-black/40 flex items-center justify-center p-4" @click.self="$emit('close')">
        <div class="w-full max-w-md bg-white rounded-xl p-6 flex flex-col gap-4">
            <h2 class="text-lg font-semibold truncate">Move "{{ item.name }}"</h2>

            <div class="flex items-center gap-2 h-9">
                <button v-if="listing.folder"
                    class="w-9 h-9 rounded-full flex items-center justify-center text-gray-600 hover:bg-gray-100"
                    aria-label="Back" @click="up">
                    <AppIcon name="back" class="w-5 h-5" />
                </button>
                <span class="flex-1 min-w-0 font-medium truncate">
                    {{ listing.folder ? listing.folder.name : 'My files' }}
                </span>
            </div>

            <ul class="h-64 overflow-y-auto border border-gray-200 rounded-lg divide-y divide-gray-100">
                <li v-if="!folders.length" class="p-4 text-sm text-gray-500">No folders here</li>
                <li v-for="f in folders" :key="f.id">
                    <button class="w-full flex items-center gap-3 px-3 py-2 text-left hover:bg-gray-50"
                        @click="load(f.id)">
                        <AppIcon name="folder" class="w-6 h-6 text-primary" />
                        <span class="truncate">{{ f.name }}</span>
                    </button>
                </li>
            </ul>

            <p v-if="error" class="text-sm text-red-600">{{ error }}</p>

            <div class="flex gap-2">
                <button class="flex-1 py-2 text-gray-700 bg-gray-100 rounded-lg hover:bg-gray-200"
                    @click="$emit('close')">Cancel</button>
                <button :disabled="same || busy"
                    class="flex-1 py-2 text-white bg-indigo-600 rounded-lg hover:bg-indigo-700 disabled:opacity-60"
                    @click="move">
                    Move here
                </button>
            </div>
        </div>
    </div>
</template>

<script setup>
const props = defineProps({
    kind: { type: String, required: true },
    item: { type: Object, required: true },
})

const emit = defineEmits(['close', 'moved'])

const api = useApi()

const origin = (props.kind === 'file' ? props.item.folder_id : props.item.parent_id) ?? null

const listing = ref({ folder: null, folders: [] })
const currentId = ref(null)
const error = ref('')
const busy = ref(false)

const same = computed(() => currentId.value === origin)

const folders = computed(() =>
    listing.value.folders.filter((f) => !(props.kind === 'folder' && f.id === props.item.id)),
)

async function load(id) {
    error.value = ''
    try {
        listing.value = await api('/api/browse', { query: { folder_id: id ?? undefined } })
        currentId.value = id ?? null
    } catch (e) {
        error.value = e?.data?.error || 'Failed to load'
    }
}

function up() {
    load(listing.value.folder?.parent_id ?? null)
}

async function move() {
    busy.value = true
    error.value = ''
    try {
        await api(`/api/${props.kind}s/${props.item.id}/move`, {
            method: 'PATCH',
            body: { parent_id: currentId.value },
        })
        emit('moved')
    } catch (e) {
        error.value = e?.data?.error || 'Something went wrong'
    } finally {
        busy.value = false
    }
}

onMounted(() => load(origin))
</script>