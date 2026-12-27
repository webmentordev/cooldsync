<template>
    <div class="fixed inset-0 z-40 bg-black/85 flex flex-col" @click.self="$emit('close')">
        <div class="flex items-center gap-2 h-14 px-4 text-white">
            <span class="flex-1 min-w-0 truncate font-medium">{{ item.name }}</span>
            <button v-if="item.owner_id === me?.id"
                class="w-9 h-9 rounded-full flex items-center justify-center hover:bg-white/20" aria-label="Get link"
                @click="$emit('link', item)">
                <AppIcon name="link" class="w-5 h-5" />
            </button>
            <button class="w-9 h-9 rounded-full flex items-center justify-center hover:bg-white/20"
                aria-label="Download" @click="$emit('download', item)">
                <AppIcon name="download" class="w-5 h-5" />
            </button>
            <button class="w-9 h-9 rounded-full flex items-center justify-center hover:bg-white/20" aria-label="Close"
                @click="$emit('close')">
                <AppIcon name="close" class="w-5 h-5" />
            </button>
        </div>

        <div class="flex-1 min-h-0 flex items-center justify-center p-4" @click.self="$emit('close')">
            <p v-if="error" class="text-white">{{ error }}</p>
            <p v-else-if="!url" class="text-white/70">Loading…</p>
            <img v-else-if="isImage" :src="url" :alt="item.name" class="max-w-full max-h-full object-contain" />
            <video v-else :src="url" controls autoplay class="max-w-full max-h-full" />
        </div>
    </div>
</template>

<script setup>
const props = defineProps({
    item: { type: Object, required: true },
})

const emit = defineEmits(['close', 'download', 'link'])

const api = useApi()

const url = ref('')
const error = ref('')
const isImage = computed(() => (props.item.mime || '').startsWith('image/'))
const { me } = useMe()

onKeyStroke('Escape', () => emit('close'))

onMounted(async () => {
    try {
        const blob = await api(`/api/files/${props.item.id}/download`, { responseType: 'blob' })
        url.value = URL.createObjectURL(blob)
    } catch {
        error.value = 'Failed to load preview'
    }
})

onBeforeUnmount(() => {
    if (url.value) URL.revokeObjectURL(url.value)
})
</script>