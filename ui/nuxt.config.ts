import tailwindcss from '@tailwindcss/vite'

export default defineNuxtConfig({
  compatibilityDate: '2025-07-15',
  devtools: { enabled: true },
  modules: ['@vueuse/nuxt'],
  ssr: false,
  runtimeConfig: {
    public: { apiBase: '' },
  },
  css: ['~/assets/css/main.css'],
  vite: {
    plugins: [tailwindcss()],
  },
  app: {
    head: {
      htmlAttrs: { lang: 'en' },
      title: 'Cooldsync: Self-Hosted Cloud Storage',
      meta: [
        { charset: 'utf-8' },
        { name: 'viewport', content: 'width=device-width, initial-scale=1' },
        {
          name: 'description',
          content:
            'Cooldsync is an open-source, self-hosted cloud storage platform shipped as a single executable binary. Store, sync, and share files on your own servers.',
        },
        {
          name: 'keywords',
          content:
            'cooldsync, self-hosted, cloud storage, file sync, file sharing, open source, single binary',
        },
        { name: 'theme-color', content: '#4f46e5' },
        { name: 'robots', content: 'index, follow' },

        { property: 'og:type', content: 'website' },
        { property: 'og:site_name', content: 'Cooldsync' },
        { property: 'og:title', content: 'Cooldsync: Self-Hosted Cloud Storage' },
        {
          property: 'og:description',
          content:
            'Open-source, self-hosted cloud storage in a single executable binary. Store, sync, and share files on your own servers.',
        },

        { name: 'twitter:card', content: 'summary' },
        { name: 'twitter:title', content: 'Cooldsync: Self-Hosted Cloud Storage' },
        {
          name: 'twitter:description',
          content:
            'Open-source, self-hosted cloud storage in a single executable binary. Store, sync, and share files on your own servers.',
        },
      ],
      link: [
        { rel: 'icon', type: 'image/svg+xml', href: '/favicon.svg' },
        { rel: 'icon', type: 'image/x-icon', href: '/favicon.ico', sizes: 'any' },
        { rel: 'apple-touch-icon', href: '/apple-touch-icon.png' },
      ],
    },
  },
})