export default defineNuxtRouteMiddleware(async () => {
    const { isLoggedIn } = useAuth()
    if (!isLoggedIn.value) return navigateTo('/login')

    const { me, load } = useMe()
    if (!me.value) {
        try {
            await load()
        } catch {
            return
        }
    }
})