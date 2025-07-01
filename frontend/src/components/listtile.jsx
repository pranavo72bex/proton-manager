import "../components/component.css";

function ListTile({ leading, installed, url }) {
    return (
        <div className="list-tile">
            <span className="list-tile-content">{leading}</span>
            {installed ? (
                <button className="list-trailing installed">Up to Date</button>
            ) : (
                url ? (
                    <a href={url} target="_blank" rel="noopener noreferrer">
                        <button className="list-trailing">Download</button>
                    </a>
                ) : (
                    <button className="list-trailing">Download</button>
                )
            )}
        </div>
    );
}

export default ListTile;