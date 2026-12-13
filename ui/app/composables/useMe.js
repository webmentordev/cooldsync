export const useMe = () => {
    const api = useApi()
    const me = useState('me', () => null)

    async function load() {
        me.value = await api('/api/me')
    }

    return { me, load }
}