import React, { version } from 'react';
import ListTile from './listtile';
import { GetInstalledProtonVersions, GetAvailableProtonVersions } from '../../wailsjs/go/main/App';
import { useQuery } from '@tanstack/react-query';

function MainPanel() {

    const { data: installed = [] } = useQuery({
        querykey: 'installedProtonVersions',
        queryFn: GetInstalledProtonVersions,
    })

    const { data: available = [] } = useQuery({
        querykey: 'availableProtonVersions',
        queryFn: GetAvailableProtonVersions,
    })
    console.log('Installed:', installed);
    console.log('Available:', available);

    return (
        <div>
            <div className="main-panel-header">
                <h2 className="main-panel-header-title">Installed</h2>
                {installed.map(version => (
                    <ListTile key={version} leading={version} installed={true} />
                ))}
            </div>
            <div className="main-panel-header">
                <h2 className="main-panel-header-title">Available Version</h2>
                {available.map(version => (
                    <ListTile key={version} leading={version} installed={false} />
                ))}
            </div>
        </div>
    );
}

export default MainPanel;