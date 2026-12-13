export const useApi = () => {
    const config = useRuntimeConfig()
    const { token, logout } = useAuth()

    return $fetch.create({
        baseURL: config.public.apiBase,
        onRequest({ options }) {
            if (token.value) {
                const headers = new Headers(options.headers)
                headers.set('Authorization', `Bearer ${token.value}`)
                options.headers = headers
            }
        },
        async onResponseError({ response }) {
            if (response.status === 401) {
                await logout()
            }
        },
    })
}