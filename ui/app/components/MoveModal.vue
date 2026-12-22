<template>
    <div class="overlay" @click.self="$emit('close')">
        <div class="card w-full max-w-md p-5 flex flex-col gap-4">
            <h2 class="font-medium truncate">Move "{{ item.name }}"</h2>

            <div class="flex items-center gap-2 h-8">
                <button v-if="listing.folder" class="icon-btn" aria-label="Back" @click="up">
                    <AppIcon name="back" class="w-4 h-4" />
                </button>
                <span class="flex-1 min-w-0 text-sm font-medium truncate">
                    {{ listing.folder ? listing.folder.name : 'My files' }}
                </span>
            </div>

            <ul class="h-64 overflow-y-auto border border-line bg-bg rounded-md divide-y divide-line">
                <li v-if="!folders.length" class="p-4 text-sm text-muted">No folders here</li>
                <li v-for="f in folders" :key="f.id">
                    <button class="menu-item rounded-none py-2" @click="load(f.id)">
                        <AppIcon name="folder" class="w-5 h-5 text-primary" />
                        <span class="truncate">{{ f.name }}</span>
                    </button>
                </li>
            </ul>

            <p v-if="error" class="alert">{{ error }}</p>

            <div class="flex justify-end gap-2">
                <button class="btn btn-ghost" @click="$emit('close')">Cancel</button>
                <button :disabled="same || busy" class="btn btn-primary" @click="move">Move here</button>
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