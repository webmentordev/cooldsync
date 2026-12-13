<template>
    <div class="flex flex-col gap-4">
        <h1 class="text-xl font-semibold">Shared with me</h1>

        <p v-if="error" class="text-sm text-red-600">{{ error }}</p>

        <ItemList :folders="data.folders" :files="data.files" :me-id="me?.id"
            @open="(id) => navigateTo({ path: '/', query: { folder: id } })" @download="onDownload" />
    </div>
</template>

<script setup>
definePageMeta({ middleware: 'auth' })

const api = useApi()
const download = useDownload()
const { me } = useMe()

const data = ref({ folders: [], files: [] })
const error = ref('')

async function onDownload(file) {
    error.value = ''
    try {
        await download(file)
    } catch (e) {
        error.value = 'Download failed'
    }
}

onMounted(async () => {
    try {
        data.value = await api('/api/shared')
    } catch (e) {
        error.value = e?.data?.error || 'Failed to load'
    }
})
</script>