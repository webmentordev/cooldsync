export const useDownload = () => {
    const api = useApi()

    return async (file) => {
        const blob = await api(`/api/files/${file.id}/download`, { responseType: 'blob' })
        const url = URL.createObjectURL(blob)
        const a = document.createElement('a')
        a.href = url
        a.download = file.name
        a.click()
        URL.revokeObjectURL(url)
    }
}