import React from 'react';
import ListTile from './listtile';
import { GetProtonGEReleases } from '../../wailsjs/go/main/App';
import { useQuery } from '@tanstack/react-query';

function MainPanel() {

    const { data: installed = [] } = useQuery({
        queryKey: ['GetProtonGEReleases'],
        queryFn: GetProtonGEReleases
    });


    return (
        <div>
            <div className="main-panel-header">
                <h2 className="main-panel-header-title">Available Version</h2>
                {installed.map(release => (
                    <ListTile
                        key={release.version}
                        leading={release.version}
                        url={release.url}
                        installed={false}
                    />
                ))}
            </div>
        </div>
    );
}

export default MainPanel;