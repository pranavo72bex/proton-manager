import "../components/component.css";

function ListTile({ leading, installed }) {
    return (
        <div className="list-tile">
            <span className="list-tile-content">{leading}</span>
            {installed ? (<button className="list-trailing installed">Up to Date</button>) : ((<button className="list-trailing">Download</button>))}
        </div>
    )
}

export default ListTile;