export const useUpload = () => {
    const config = useRuntimeConfig()
    const { token, logout } = useAuth()

    return (file, folderId, onProgress, useS3 = false, optimize = false) =>
        new Promise((resolve, reject) => {
            const xhr = new XMLHttpRequest()
            const params = new URLSearchParams()
            if (folderId) params.set('folder_id', folderId)
            if (useS3) params.set('s3', 'true')
            if (optimize) params.set('optimize', 'true')
                
            xhr.open('POST', `${config.public.apiBase}/api/files?${params}`)
            xhr.setRequestHeader('Authorization', `Bearer ${token.value}`)

            xhr.upload.onprogress = (e) => {
                if (e.lengthComputable) onProgress(Math.min(e.loaded, file.size))
            }

            xhr.onload = () => {
                if (xhr.status === 401) {
                    logout()
                    return reject(new Error('Session expired'))
                }
                if (xhr.status >= 200 && xhr.status < 300) return resolve()

                let message = 'Upload failed'
                try {
                    message = JSON.parse(xhr.responseText).error || message
                } catch {}
                reject(new Error(message))
            }

            xhr.onerror = () => reject(new Error('Cannot reach the server'))

            const body = new FormData()
            body.append('file', file)
            xhr.send(body)
        })
}