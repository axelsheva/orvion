import React from 'react'
import { createRoot } from 'react-dom/client'
import '@fontsource-variable/inter/wght.css'
import '@fontsource/ibm-plex-mono/latin-400.css'
import '@fontsource/ibm-plex-mono/cyrillic-400.css'
import './styles.css'
import { App } from './App.jsx'
import { Simulator, mode, legacy } from '../../orvion-simulator/ui/session.jsx'
import { Shared } from './Shared.jsx'
import '../../orvion-simulator/ui/simulator.css'
import { NetworkApp } from '../../orvion-simulator/ui/network/App.jsx'
import '../../orvion-simulator/ui/network/network.css'
import { RenderWorkspace } from './render/Workspace.jsx'
const role = mode('web')

function Root() {
  const useWorkspace = () =>
    role === 'web' &&
    !legacy &&
    (!location.hash ||
      location.hash === '#/' ||
      location.hash.startsWith('#/workspace') ||
      /^#\/(?:cloud|storage|inference)(?:[/?]|$)/.test(location.hash))
  const [workspace, select] = React.useState(useWorkspace)
  React.useEffect(() => {
    const onHash = () => select(useWorkspace())
    window.addEventListener('hashchange', onHash)
    return () => window.removeEventListener('hashchange', onHash)
  }, [])
  if (workspace) return <RenderWorkspace />
  if (!role) return <App />
  return <Simulator role={role}>{legacy ? <Shared /> : <NetworkApp />}</Simulator>
}

createRoot(document.getElementById('root')).render(
  <React.StrictMode>
    <Root />
  </React.StrictMode>,
)
