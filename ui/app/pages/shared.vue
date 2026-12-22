<template>
    <div class="min-h-screen bg-bg">
        <div class="bar">
            <h1 class="font-medium">Shared with you</h1>
        </div>

        <p v-if="error" class="alert mx-4 mt-3">{{ error }}</p>

        <ItemList :folders="data.folders" :files="data.files" :me-id="me?.id" show-owner
            empty-title="Nothing shared with you yet"
            empty-hint="Files and folders other people share with you will show up here"
            @open="(id) => navigateTo({ path: '/', query: { folder: id } })" @download="onDownload"
            @preview="(item) => (previewTarget = item)" />

        <PreviewModal v-if="previewTarget" :item="previewTarget" @close="previewTarget = null" @download="onDownload" />
    </div>
</template>

<script setup>
definePageMeta({ middleware: 'auth' })

const api = useApi()
const download = useDownload()
const { me } = useMe()

const data = ref({ folders: [], files: [] })
const error = ref('')
const previewTarget = ref(null)

async function onDownload(file) {
    error.value = ''
    try {
        await download(file)
    } catch {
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