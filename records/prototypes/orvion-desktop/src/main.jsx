import React from 'react'
import { createRoot } from 'react-dom/client'
import '@fontsource-variable/inter/wght.css'
import '@fontsource/ibm-plex-mono/latin-400.css'
import '@fontsource/ibm-plex-mono/cyrillic-400.css'
import '../../orvion-operator/src/styles.css'
import './styles.css'
import { App } from './App.jsx'
import { Simulator, mode, legacy } from '../../orvion-simulator/ui/session.jsx'
import { Shared } from './Shared.jsx'
import '../../orvion-simulator/ui/simulator.css'
import { NetworkApp } from '../../orvion-simulator/ui/network/App.jsx'
import '../../orvion-simulator/ui/network/network.css'
const role = mode('desktop')

createRoot(document.getElementById('root')).render(
  <React.StrictMode>
    {role ? (
      <Simulator role={role}>
        {legacy ? <Shared /> : <NetworkApp />}
      </Simulator>
    ) : (
      <App />
    )}
  </React.StrictMode>,
)
