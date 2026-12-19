<template>
    <div>
        <div class="sticky top-0 z-20 flex items-center h-14 px-4 bg-white border-b border-gray-200">
            <h1 class="text-lg font-semibold">Shared with you</h1>
        </div>

        <p v-if="error" class="mx-4 mt-3 px-3 py-2 rounded-lg bg-red-50 text-sm text-red-700">{{ error }}</p>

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